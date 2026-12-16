//! HTTP/1.1 wire handling on the server thread: read one request with
//! `Connection: close` semantics, run the guards, and dispatch. Guard order
//! is fixed: bearer auth, then Host, then Origin, then method/path, then the
//! body cap and payload parsing. Rejections before dispatch never touch app
//! state; accepted work is queued to the UI thread and executed there.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use rustls::ServerConnection;
use rustls::StreamOwned;

use super::dispatch::{ApiRejection, error_body, success_body};
use super::parse::parse_operation;
use super::request::{check_guards, operation_from_path, parse_request_line, read_header_block};
use crate::ui::operations::{OperationError, OperationOutput, OperationRequest};

/// Request body cap: 1 MiB.
pub(crate) const MAX_BODY_BYTES: u64 = 1024 * 1024;
/// Default socket read timeout for one connection.
pub(crate) const READ_TIMEOUT: Duration = Duration::from_secs(10);
/// Default socket write timeout for one connection.
pub(crate) const WRITE_TIMEOUT: Duration = Duration::from_secs(10);
/// How long the server thread waits for the UI thread to execute one job.
pub(crate) const REPLY_TIMEOUT: Duration = Duration::from_secs(10);

/// The timeout settings of one server run. `read_budget` is deliberately
/// separate from the per-recv `read` timeout: a peer trickling bytes just
/// inside `read` must still hit the overall budget.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ServerTimeouts {
    pub(crate) read: Duration,
    pub(crate) write: Duration,
    pub(crate) reply: Duration,
    pub(crate) read_budget: Duration,
}

impl Default for ServerTimeouts {
    fn default() -> Self {
        Self {
            read: READ_TIMEOUT,
            write: WRITE_TIMEOUT,
            reply: REPLY_TIMEOUT,
            read_budget: READ_TIMEOUT,
        }
    }
}

/// One queued operation: the typed request plus the reply slot the server
/// thread blocks on. The UI thread is the only receiver and executor.
/// `cancelled` is set by the server thread when it abandons the wait
/// (reply timeout or shutdown): a cancelled job must never execute, even
/// if the UI thread drains it later — the client was already told it failed.
pub(crate) struct ApiJob {
    pub(crate) request: OperationRequest,
    pub(crate) reply: Sender<Result<OperationOutput, OperationError>>,
    pub(crate) cancelled: std::sync::Arc<AtomicBool>,
}

/// Everything one connection needs from the running server.
pub(crate) struct ConnectionContext {
    pub(crate) port: u16,
    pub(crate) token: String,
    pub(crate) sender: Sender<ApiJob>,
    pub(crate) queued: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    pub(crate) shutdown: std::sync::Arc<AtomicBool>,
    /// Overall deadline budget for reading headers + body on one
    /// connection, so a trickling peer cannot hold the single server
    /// thread indefinitely (per-recv socket timeouts alone reset on
    /// every trickled byte).
    pub(crate) read_budget: Duration,
    pub(crate) reply_timeout: Duration,
}

/// Why serving stopped without a response: the peer vanished, timed out, or
/// the server is shutting down. The connection simply closes.
pub(crate) enum ServeError {
    Reject(ApiRejection),
    Silent,
}

type ServeResult = Result<(u16, String), ServeError>;

type TlsStream = StreamOwned<ServerConnection, TcpStream>;

/// Serve exactly one request on `tcp`, then close. TLS handshake failures
/// (e.g. a plaintext probe) close silently before any byte is parsed.
pub(crate) fn handle_connection(
    tcp: TcpStream,
    config: std::sync::Arc<rustls::ServerConfig>,
    context: &ConnectionContext,
    read_timeout: Duration,
    write_timeout: Duration,
) {
    let _ = tcp.set_read_timeout(Some(read_timeout));
    let _ = tcp.set_write_timeout(Some(write_timeout));
    let _ = tcp.set_nodelay(true);
    let Ok(connection) = ServerConnection::new(config) else {
        return;
    };
    let stream = StreamOwned::new(connection, tcp);
    let mut reader = BufReader::new(stream);
    match serve_one(&mut reader, context) {
        Ok((status, body)) => write_response(reader.get_mut(), status, &body),
        Err(ServeError::Reject(rejection)) => {
            let body = error_body(&rejection);
            write_response(reader.get_mut(), rejection.status(), &body);
        }
        Err(ServeError::Silent) => {}
    }
}

fn write_response(stream: &mut TlsStream, status: u16, body: &str) {
    let reason = reason_phrase(status);
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: application/json\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
    // A clean TLS close: clients read the `Connection: close` body to a
    // proper EOF instead of an abrupt-quit error.
    let _ = stream.conn.send_close_notify();
    let _ = stream.flush();
}

fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        413 => "Payload Too Large",
        431 => "Request Header Fields Too Large",
        _ => "Internal Server Error",
    }
}

fn reject(rejection: ApiRejection) -> ServeResult {
    Err(ServeError::Reject(rejection))
}

fn silent() -> ServeResult {
    Err(ServeError::Silent)
}

fn serve_one(reader: &mut BufReader<TlsStream>, context: &ConnectionContext) -> ServeResult {
    // One overall deadline for headers + body (see `read_budget`).
    let deadline = Instant::now() + context.read_budget;
    let (request_line, headers) = read_header_block(reader, deadline)?;
    let Some((method, path)) = parse_request_line(&request_line) else {
        return reject(ApiRejection::validation_failed(
            "request line must be `METHOD /path HTTP/1.1`",
        ));
    };
    if let Err(rejection) = check_guards(&headers, context.port, &context.token) {
        return reject(rejection);
    }
    if method != "POST" {
        return reject(ApiRejection::method_not_allowed());
    }
    let Some(operation) = operation_from_path(&path) else {
        return reject(ApiRejection::not_found(format!(
            "path must be /op/<operation>, got \"{path}\""
        )));
    };
    // Unknown operations are rejected here, before any body is read.
    if !super::reference::OPERATIONS
        .iter()
        .any(|spec| spec.name == operation)
    {
        return reject(ApiRejection::unknown_operation(operation));
    }
    if headers.get("transfer-encoding").is_some() {
        return reject(ApiRejection::validation_failed(
            "Transfer-Encoding is not supported; send a Content-Length body",
        ));
    }
    let Some(content_length) = headers
        .get("content-length")
        .and_then(|value| value.parse::<u64>().ok())
    else {
        return reject(ApiRejection::validation_failed(
            "a numeric Content-Length header is required",
        ));
    };
    if content_length > MAX_BODY_BYTES {
        return reject(ApiRejection::payload_too_large());
    }
    let expects_continue = headers
        .get("expect")
        .is_some_and(|value| value.eq_ignore_ascii_case("100-continue"));
    if expects_continue {
        // Interim response is what lets curl send the body after the 413
        // check above has already passed.
        if reader
            .get_mut()
            .write_all(b"HTTP/1.1 100 Continue\r\n\r\n")
            .is_err()
        {
            return silent();
        }
        let _ = reader.get_mut().flush();
    }
    let body_bytes = match read_body(reader, content_length as usize, deadline) {
        Ok(bytes) => bytes,
        Err(()) => return silent(),
    };
    let value: serde_json::Value = if body_bytes.is_empty() {
        serde_json::Value::Null
    } else {
        match serde_json::from_slice(&body_bytes) {
            Ok(value) => value,
            Err(error) => {
                return reject(ApiRejection::validation_failed(format!(
                    "request body is not valid JSON: {error}"
                )));
            }
        }
    };
    let request = match parse_operation(operation, &value) {
        Ok(request) => request,
        Err(rejection) => return reject(rejection),
    };
    match dispatch(context, request) {
        Ok(output) => Ok((200, success_body(&output))),
        Err(rejection) => reject(rejection),
    }
}

/// Read exactly `length` body bytes under the connection deadline,
/// checking the budget between chunks so a trickling peer still times
/// out overall. Any failure is a silent close (the peer is gone, stalled,
/// or past its budget — a response would go nowhere useful).
fn read_body(
    reader: &mut BufReader<TlsStream>,
    length: usize,
    deadline: Instant,
) -> Result<Vec<u8>, ()> {
    let mut body = Vec::with_capacity(length);
    while body.len() < length {
        if Instant::now() >= deadline {
            return Err(());
        }
        let buffered = reader.fill_buf().map_err(|_| ())?;
        if buffered.is_empty() {
            return Err(());
        }
        let take = (length - body.len()).min(buffered.len());
        body.extend_from_slice(&buffered[..take]);
        reader.consume(take);
    }
    Ok(body)
}

/// Queue one validated operation for the UI thread and wait for its reply,
/// abandoning the wait when the server shuts down.
fn dispatch(
    context: &ConnectionContext,
    request: OperationRequest,
) -> Result<OperationOutput, ApiRejection> {
    let (reply_sender, reply_receiver) = std::sync::mpsc::channel();
    let cancelled = std::sync::Arc::new(AtomicBool::new(false));
    context.queued.fetch_add(1, Ordering::SeqCst);
    let sent = context.sender.send(ApiJob {
        request,
        reply: reply_sender,
        cancelled: std::sync::Arc::clone(&cancelled),
    });
    let result = match sent {
        Ok(()) => wait_for_reply(context, &reply_receiver, &cancelled),
        Err(_) => Err(ApiRejection::io_error(
            "operation dispatcher is unavailable",
        )),
    };
    context.queued.fetch_sub(1, Ordering::SeqCst);
    result
}

fn wait_for_reply(
    context: &ConnectionContext,
    reply_receiver: &std::sync::mpsc::Receiver<Result<OperationOutput, OperationError>>,
    cancelled: &std::sync::Arc<AtomicBool>,
) -> Result<OperationOutput, ApiRejection> {
    let deadline = Instant::now() + context.reply_timeout;
    loop {
        match reply_receiver.recv_timeout(Duration::from_millis(50)) {
            Ok(Ok(output)) => return Ok(output),
            Ok(Err(error)) => return Err(ApiRejection::from_operation(&error)),
            Err(RecvTimeoutError::Timeout) => {
                let abandonment = if context.shutdown.load(Ordering::SeqCst) {
                    Some("server is shutting down")
                } else if Instant::now() >= deadline {
                    Some("timed out waiting for the UI thread to execute the operation")
                } else {
                    None
                };
                if let Some(message) = abandonment {
                    // The client is about to be told this failed; the job
                    // must not execute if the UI thread drains it later.
                    cancelled.store(true, Ordering::SeqCst);
                    return Err(ApiRejection::io_error(message));
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                cancelled.store(true, Ordering::SeqCst);
                return Err(ApiRejection::io_error(
                    "operation reply channel closed before execution",
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reason_phrases_cover_the_envelope_table() {
        assert_eq!(reason_phrase(200), "OK");
        assert_eq!(reason_phrase(409), "Conflict");
        assert_eq!(reason_phrase(413), "Payload Too Large");
    }
}
