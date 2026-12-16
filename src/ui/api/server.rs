//! The app-owned API server: lazy start on an ephemeral loopback port, one
//! blocking server thread, clean shutdown, and the [`App`] seams the UI loop
//! and chat activation use (`start_api`, `drain_api_requests`, `stop_api`).
//!
//! Channel plumbing (named for later tickets): the server thread sends
//! [`ApiJob`]s over `request_sender`; the UI thread owns `request_receiver`
//! and runs every job through `operations::execute`, replying on the job's
//! reply slot. One connection at a time is served, so executions are
//! sequential on the single writer thread. The loopback facts a chat run
//! needs ride [`ApiEndpoint::environment`] under the `BGMRAT_API_*` names.

use std::io;
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use thiserror::Error;

use super::certificates::{
    GeneratedCert, TempCertFiles, generate_cert, random_token, write_temp_files,
};
use super::wire::{ApiJob, ConnectionContext, ServerTimeouts, handle_connection};

/// Environment variable carrying the API base URL (`https://127.0.0.1:<port>`).
pub const ENV_API_URL: &str = "BGMRAT_API_URL";
/// Environment variable carrying the per-launch bearer token.
pub const ENV_API_TOKEN: &str = "BGMRAT_API_TOKEN";
/// Environment variable carrying the PEM certificate path for `curl --cacert`.
pub const ENV_API_CACERT: &str = "BGMRAT_API_CACERT";

/// Why the server could not start.
#[derive(Debug, Error)]
pub enum ApiError {
    #[error("api io: {0}")]
    Io(#[from] io::Error),
    #[error("api tls: {0}")]
    Tls(#[from] rustls::Error),
    #[error("api certificate: {0}")]
    Certificate(#[from] rcgen::Error),
}

/// The live loopback facts of one server run, handed to later tickets
/// (chat-run environment, addendum) verbatim.
#[derive(Debug, Clone)]
pub struct ApiEndpoint {
    pub base_url: String,
    pub token: String,
    pub cacert_path: PathBuf,
    pub port: u16,
}

impl ApiEndpoint {
    /// The `BGMRAT_API_*` environment contract for a chat run's child
    /// process: names in spec order, values from this launch only.
    pub fn environment(&self) -> [(&'static str, String); 3] {
        [
            (ENV_API_URL, self.base_url.clone()),
            (ENV_API_TOKEN, self.token.clone()),
            (ENV_API_CACERT, self.cacert_path.display().to_string()),
        ]
    }
}

struct RunningServer {
    endpoint: ApiEndpoint,
    /// Retained only so test TLS clients can trust this launch's cert.
    #[cfg(test)]
    cert_der: Vec<u8>,
    handle: Option<JoinHandle<()>>,
    // Drop guard: removal side effect in `Drop` (see `stop`); the field
    // value itself is read only by test introspection.
    #[allow(dead_code)]
    cert_files: TempCertFiles,
}

/// The lazily started HTTPS operation server. Construction binds nothing;
/// `start` generates this launch's cert/token, writes the temp files, binds
/// an ephemeral `127.0.0.1` port and spawns the accept thread. `stop` (and
/// drop, for quit/panic) joins the thread and removes the temp files.
pub struct ApiServer {
    shutdown: Arc<AtomicBool>,
    queued: Arc<AtomicUsize>,
    request_sender: mpsc::Sender<ApiJob>,
    /// Drained only by `App::drain_api_requests` on the UI thread.
    pub(crate) request_receiver: mpsc::Receiver<ApiJob>,
    running: Option<RunningServer>,
}

impl ApiServer {
    pub fn new() -> Self {
        let (request_sender, request_receiver) = mpsc::channel();
        Self {
            shutdown: Arc::new(AtomicBool::new(false)),
            queued: Arc::new(AtomicUsize::new(0)),
            request_sender,
            request_receiver,
            running: None,
        }
    }

    /// Start with the default timeouts. Idempotent while running.
    pub fn start(&mut self) -> Result<ApiEndpoint, ApiError> {
        self.start_inner(ServerTimeouts::default())
    }

    /// Start (or report the running endpoint) with explicit timeouts.
    /// Test seam for fast stall/abandon/trickle tests; production goes
    /// through `start`.
    #[cfg(test)]
    pub(crate) fn start_with_timeouts(
        &mut self,
        timeouts: ServerTimeouts,
    ) -> Result<ApiEndpoint, ApiError> {
        self.start_inner(timeouts)
    }

    fn start_inner(&mut self, timeouts: ServerTimeouts) -> Result<ApiEndpoint, ApiError> {
        if let Some(running) = &self.running {
            return Ok(running.endpoint.clone());
        }
        self.shutdown.store(false, Ordering::SeqCst);
        let generated = generate_cert()?;
        let cert_files = write_temp_files(&generated)?;
        // On any start error past this point the TempCertFiles guard drops
        // and removes the partial pair.
        let config = server_config(&generated)?;
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        let endpoint = ApiEndpoint {
            base_url: format!("https://127.0.0.1:{port}"),
            token: random_token(),
            cacert_path: cert_files.cert_path.clone(),
            port,
        };
        let context = ConnectionContext {
            port,
            token: endpoint.token.clone(),
            sender: self.request_sender.clone(),
            queued: Arc::clone(&self.queued),
            shutdown: Arc::clone(&self.shutdown),
            read_budget: timeouts.read_budget,
            reply_timeout: timeouts.reply,
        };
        let config = Arc::new(config);
        let shutdown = Arc::clone(&self.shutdown);
        let handle = std::thread::Builder::new()
            .name("bgmrat-api".to_owned())
            .spawn(move || {
                accept_loop(
                    listener,
                    config,
                    context,
                    shutdown,
                    timeouts.read,
                    timeouts.write,
                );
            })
            .map_err(io::Error::from)?;
        let endpoint_clone = endpoint.clone();
        #[cfg(test)]
        let cert_der = generated.cert_der.clone();
        self.running = Some(RunningServer {
            endpoint,
            #[cfg(test)]
            cert_der,
            handle: Some(handle),
            cert_files,
        });
        Ok(endpoint_clone)
    }

    /// Stop the accept thread, join it, and remove the cert/key temp files.
    /// Safe to call when never started.
    pub fn stop(&mut self) {
        let Some(mut running) = self.running.take() else {
            return;
        };
        self.shutdown.store(true, Ordering::SeqCst);
        // Wake a blocked `accept` so the thread sees the shutdown flag; the
        // dummy connection is never served.
        let _ = TcpStream::connect(("127.0.0.1", running.endpoint.port));
        if let Some(handle) = running.handle.take() {
            let _ = handle.join();
        }
        // `running` (and its TempCertFiles guard) drops here: files removed.
        drop(running);
        // Discard jobs queued by the stopped run: they were cancelled by the
        // server thread on shutdown and must never execute under a later
        // run's token. The UI thread is the caller, so no drain races this.
        while self.request_receiver.try_recv().is_ok() {}
    }

    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    pub fn endpoint(&self) -> Option<&ApiEndpoint> {
        self.running.as_ref().map(|running| &running.endpoint)
    }

    /// The key temp file of the running server (tests and cleanup checks).
    #[cfg(test)]
    pub(crate) fn key_path(&self) -> Option<PathBuf> {
        self.running
            .as_ref()
            .map(|running| running.cert_files.key_path.clone())
    }

    /// The running certificate in DER, for TLS clients in tests.
    #[cfg(test)]
    pub(crate) fn cert_der(&self) -> Option<Vec<u8>> {
        self.running
            .as_ref()
            .map(|running| running.cert_der.clone())
    }

    /// Jobs handed to the UI channel but not yet answered — the barrier the
    /// sequential-execution test observes ordering through.
    #[cfg(test)]
    pub(crate) fn queued_requests(&self) -> usize {
        self.queued.load(Ordering::SeqCst)
    }
}

impl Default for ApiServer {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ApiServer {
    fn drop(&mut self) {
        self.stop();
    }
}

// The ring provider is deliberate: it is the backend rcgen (cert generation)
// and rustls share here, keeping one crypto stack. Post-quantum key exchange
// is irrelevant on an ephemeral loopback listener.
#[allow(deprecated)]
fn server_config(generated: &GeneratedCert) -> Result<rustls::ServerConfig, rustls::Error> {
    let cert = CertificateDer::from(generated.cert_der.clone());
    let key = PrivateKeyDer::Pkcs8(generated.key_der.clone().into());
    Ok(rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_no_client_auth()
    .with_single_cert(vec![cert], key)?)
}

fn accept_loop(
    listener: TcpListener,
    config: Arc<rustls::ServerConfig>,
    context: ConnectionContext,
    shutdown: Arc<AtomicBool>,
    read_timeout: Duration,
    write_timeout: Duration,
) {
    loop {
        if shutdown.load(Ordering::SeqCst) {
            return;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if shutdown.load(Ordering::SeqCst) {
                    return;
                }
                // One connection at a time: this is what makes execution
                // sequential, on top of the single UI writer thread.
                handle_connection(
                    stream,
                    Arc::clone(&config),
                    &context,
                    read_timeout,
                    write_timeout,
                );
            }
            Err(_) => {
                if shutdown.load(Ordering::SeqCst) {
                    return;
                }
            }
        }
    }
}
