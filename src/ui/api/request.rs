//! Request-head parsing and the guard gauntlet: read the request line and
//! headers under a size cap, then check bearer auth, Host and Origin in
//! that fixed order. Kept apart from `wire` so each file owns one concern
//! (bytes on the socket vs. what the bytes mean).

use std::io::BufRead;
use std::time::Instant;

use super::certificates::constant_time_eq;
use super::dispatch::ApiRejection;

/// Header block cap, request line included.
pub(crate) const MAX_HEADER_BYTES: usize = 16 * 1024;

/// How reading a header block can fail: silently (peer gone or timed out —
/// close without answering) or with a structured rejection to send back.
pub(crate) enum HeaderError {
    Silent,
    Reject(ApiRejection),
}

impl From<HeaderError> for super::wire::ServeError {
    fn from(error: HeaderError) -> Self {
        match error {
            HeaderError::Silent => Self::Silent,
            HeaderError::Reject(rejection) => Self::Reject(rejection),
        }
    }
}

/// Read the request line and headers up to the blank line, capped. A peer
/// that stalls or vanishes mid-block is a silent close; the timeout on the
/// socket is what bounds the wait.
///
/// Reading is chunk-wise (`fill_buf`/`consume`) rather than line-wise so
/// both bounds are enforced incrementally: the byte cap fires mid-line
/// (before any newline arrives) and `deadline` bounds the whole block
/// even when a peer trickles bytes faster than the per-recv timeout.
pub(crate) fn read_header_block<R: BufRead>(
    reader: &mut R,
    deadline: Instant,
) -> Result<(String, Headers), HeaderError> {
    let mut lines: Vec<String> = Vec::new();
    let mut current: Vec<u8> = Vec::new();
    let mut total = 0usize;
    'lines: loop {
        loop {
            if Instant::now() >= deadline {
                return Err(HeaderError::Silent);
            }
            // EOF or a read timeout (including the TLS handshake failing on
            // a plaintext probe): close without answering.
            let buffered = match reader.fill_buf() {
                Ok([]) => return Err(HeaderError::Silent),
                Ok(buf) => buf,
                Err(_) => return Err(HeaderError::Silent),
            };
            let (take, line_done) = match buffered.iter().position(|b| *b == b'\n') {
                Some(index) => (index + 1, true),
                None => (buffered.len(), false),
            };
            total += take;
            if total > MAX_HEADER_BYTES {
                return Err(HeaderError::Reject(ApiRejection::headers_too_large()));
            }
            current.extend_from_slice(&buffered[..take]);
            reader.consume(take);
            if line_done {
                break;
            }
        }
        let text = String::from_utf8_lossy(&current)
            .trim_end_matches(['\r', '\n'])
            .to_owned();
        current.clear();
        if text.is_empty() {
            break 'lines;
        }
        lines.push(text);
    }
    let Some((request_line, header_lines)) = lines.split_first() else {
        return Err(HeaderError::Reject(ApiRejection::validation_failed(
            "empty request",
        )));
    };
    let mut pairs = Vec::with_capacity(header_lines.len());
    for line in header_lines {
        let Some((name, value)) = line.split_once(':') else {
            return Err(HeaderError::Reject(ApiRejection::validation_failed(
                format!("malformed header line \"{line}\""),
            )));
        };
        pairs.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
    }
    Ok((request_line.clone(), Headers(pairs)))
}

/// Case-insensitive header lookup over the parsed pairs (names are stored
/// lowercased). The first occurrence wins; duplicate Host headers are a
/// guard failure, handled in `check_guards`.
pub(crate) struct Headers(Vec<(String, String)>);

impl Headers {
    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    pub(crate) fn count(&self, name: &str) -> usize {
        self.0.iter().filter(|(n, _)| n == name).count()
    }
}

pub(crate) fn parse_request_line(line: &str) -> Option<(String, String)> {
    let mut parts = line.split_whitespace();
    let method = parts.next()?;
    let path = parts.next()?;
    let version = parts.next()?;
    if parts.next().is_some() || version != "HTTP/1.1" {
        return None;
    }
    Some((method.to_owned(), path.to_owned()))
}

/// The guard gauntlet, in order: bearer token, exactly-one exact Host, then
/// Origin when present. Anything else is rejected before dispatch.
pub(crate) fn check_guards(headers: &Headers, port: u16, token: &str) -> Result<(), ApiRejection> {
    // The scheme is case-insensitive per RFC 9110; the token itself is an
    // exact, constant-time comparison.
    let authorized = headers.get("authorization").is_some_and(|value| {
        value.split_once(' ').is_some_and(|(scheme, presented)| {
            scheme.eq_ignore_ascii_case("bearer")
                && constant_time_eq(presented.as_bytes(), token.as_bytes())
        })
    });
    if !authorized {
        return Err(ApiRejection::unauthorized());
    }
    let host_ok = headers.count("host") == 1
        && matches!(
            headers.get("host"),
            Some(host)
                if host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
        );
    if !host_ok {
        return Err(ApiRejection::forbidden(format!(
            "Host must be exactly 127.0.0.1:{port} or localhost:{port}"
        )));
    }
    if let Some(origin) = headers.get("origin") {
        let origin_ok = origin == format!("https://127.0.0.1:{port}")
            || origin == format!("https://localhost:{port}");
        if !origin_ok {
            return Err(ApiRejection::forbidden(format!(
                "Origin must be exactly https://127.0.0.1:{port} or https://localhost:{port}"
            )));
        }
    }
    Ok(())
}

/// `/op/<operation>` with one non-empty segment and nothing else: a query
/// string or extra segment is a path-validation failure, not stripped.
pub(crate) fn operation_from_path(path: &str) -> Option<&str> {
    if path.contains('?') {
        return None;
    }
    let operation = path.strip_prefix("/op/")?;
    if operation.is_empty() || operation.contains('/') {
        return None;
    }
    Some(operation)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_lines_require_http_1_1() {
        assert_eq!(
            parse_request_line("POST /op/list_songs HTTP/1.1"),
            Some(("POST".to_owned(), "/op/list_songs".to_owned()))
        );
        assert_eq!(parse_request_line("POST /op/list_songs HTTP/1.0"), None);
        assert_eq!(parse_request_line("POST /op/list_songs"), None);
        assert_eq!(parse_request_line("garbage"), None);
    }

    #[test]
    fn operation_paths_take_exactly_one_segment() {
        assert_eq!(operation_from_path("/op/list_songs"), Some("list_songs"));
        assert_eq!(operation_from_path("/op/list_songs?x=1"), None);
        assert_eq!(operation_from_path("/op/"), None);
        assert_eq!(operation_from_path("/op/a/b"), None);
        assert_eq!(operation_from_path("/other"), None);
    }
}
