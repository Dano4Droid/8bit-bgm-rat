//! HTTPS API integration tests: real loopback TLS against the shared
//! operation layer, drained through the app exactly as the UI loop does.
//! Every server binds an ephemeral port; every app lives in a temp dir.

mod app_family;
mod batch;
mod chord_progression_create;
mod cli;
mod curl;
mod doc_edits;
mod file_ops;
mod generate_song;
mod generator_update;
mod guards;
mod library_chord_symbols;
mod library_generator;
mod lifecycle;
mod operations;
mod pattern_chord_symbols;
mod reference;
mod regenerate_overrides;
mod regenerate_preview;
mod regenerate_slot;
mod regenerate_slot_wire;
mod sfx_guard;
mod song_analysis;
mod undo_redo;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::model::ids::PatternId;
use crate::ui::App;
use crate::ui::api::ApiEndpoint;
use crate::ui::test_support::RecordingAudio;

pub(crate) const WAIT: Duration = Duration::from_secs(10);

pub(crate) struct StartedApp {
    pub(crate) _directory: tempfile::TempDir,
    pub(crate) app: App,
    pub(crate) endpoint: ApiEndpoint,
    pub(crate) pattern_id: PatternId,
}

/// An app with one pattern and the API started through its lazy start seam.
pub(crate) fn started_app() -> StartedApp {
    let directory = tempfile::tempdir().expect("temp dir");
    let (audio, _log) = RecordingAudio::new();
    let mut app = App::new(Box::new(audio), directory.path());
    app.new_empty_pattern();
    let pattern_id = app
        .song
        .as_ref()
        .and_then(|song| song.patterns.first())
        .expect("one pattern")
        .id;
    // Clean baseline: ignore the setup edit's own snapshot and dirty flag.
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    let endpoint = app.start_api().expect("api starts");
    StartedApp {
        _directory: directory,
        app,
        endpoint,
        pattern_id,
    }
}

/// Append the default Arrangement reference to `pattern_id` so a delete is a
/// referenced delete, mirroring the operation layer's own seam tests.
pub(crate) fn reference_pattern(server: &mut StartedApp) {
    let id = server.pattern_id;
    server
        .app
        .song
        .as_mut()
        .expect("song")
        .arrangement
        .clone_from(&vec![id, id]);
}

/// Remove the API-only pattern `chord` fields from a `get_song` document so
/// it can be compared with the model's own serialization.
pub(crate) fn without_pattern_chords(mut document: Value) -> Value {
    for pattern in document["patterns"].as_array_mut().expect("patterns array") {
        pattern
            .as_object_mut()
            .expect("pattern object")
            .remove("chord");
    }
    document
}

pub(crate) fn pattern_name(server: &StartedApp, id: PatternId) -> String {
    server
        .app
        .song
        .as_ref()
        .and_then(|song| song.pattern(id))
        .expect("pattern exists")
        .name
        .clone()
}

/// One raw HTTP request to send over TLS. Defaults are the happy path; a test
/// overrides exactly the field it wants to break.
pub(crate) struct TestRequest {
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) host: Option<String>,
    pub(crate) authorization: Option<String>,
    pub(crate) origin: Option<String>,
    pub(crate) extra_headers: Vec<(String, String)>,
    pub(crate) content_length: Option<u64>,
    pub(crate) body: String,
    pub(crate) send_body: bool,
}

impl TestRequest {
    pub(crate) fn post(endpoint: &ApiEndpoint, operation: &str, body: impl Into<String>) -> Self {
        Self {
            method: "POST".to_owned(),
            path: format!("/op/{operation}"),
            host: Some(format!("127.0.0.1:{}", endpoint.port)),
            authorization: Some(format!("Bearer {}", endpoint.token)),
            origin: None,
            extra_headers: Vec::new(),
            content_length: None,
            body: body.into(),
            send_body: true,
        }
    }

    pub(crate) fn render(&self) -> String {
        let mut out = format!("{} {} HTTP/1.1\r\n", self.method, self.path);
        if let Some(host) = &self.host {
            out.push_str(&format!("Host: {host}\r\n"));
        }
        if let Some(authorization) = &self.authorization {
            out.push_str(&format!("Authorization: {authorization}\r\n"));
        }
        if let Some(origin) = &self.origin {
            out.push_str(&format!("Origin: {origin}\r\n"));
        }
        for (name, value) in &self.extra_headers {
            out.push_str(&format!("{name}: {value}\r\n"));
        }
        let length = self.content_length.unwrap_or(self.body.len() as u64);
        out.push_str(&format!("Content-Length: {length}\r\n"));
        out.push_str("Content-Type: application/json\r\n");
        out.push_str("Connection: close\r\n");
        out.push_str("\r\n");
        if self.send_body {
            out.push_str(&self.body);
        }
        out
    }
}

#[derive(Debug)]
pub(crate) struct HttpResponse {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: String,
}

impl HttpResponse {
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub(crate) fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|e| panic!("response body is JSON ({e}): {}", self.body))
    }

    pub(crate) fn error_code(&self) -> String {
        self.json()["error"]["code"]
            .as_str()
            .expect("structured error code")
            .to_owned()
    }
}

pub(crate) fn parse_response(raw: &[u8]) -> HttpResponse {
    let text = String::from_utf8_lossy(raw);
    let (head, body) = text
        .split_once("\r\n\r\n")
        .unwrap_or_else(|| panic!("response carries a header block: {text:?}"));
    let mut lines = head.lines();
    let status_line = lines.next().expect("status line");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| panic!("status line parses: {status_line}"));
    let headers = lines
        .filter_map(|line| {
            line.split_once(':')
                .map(|(n, v)| (n.trim().to_owned(), v.trim().to_owned()))
        })
        .collect();
    HttpResponse {
        status,
        headers,
        body: body.to_owned(),
    }
}

/// A rustls client stream trusting only this launch's generated certificate.
#[allow(deprecated)] // ring provider: see `server::server_config`.
pub(crate) fn tls_stream(
    endpoint: &ApiEndpoint,
    cert_der: &[u8],
) -> rustls::StreamOwned<rustls::ClientConnection, TcpStream> {
    let mut roots = rustls::RootCertStore::empty();
    roots
        .add(rustls::pki_types::CertificateDer::from(cert_der.to_vec()))
        .expect("generated cert is a valid root");
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .expect("default protocol versions")
    .with_root_certificates(roots)
    .with_no_client_auth();
    let server_name = rustls::pki_types::ServerName::try_from("localhost").expect("localhost name");
    let connection =
        rustls::ClientConnection::new(Arc::new(config), server_name).expect("client connection");
    let tcp = TcpStream::connect(("127.0.0.1", endpoint.port)).expect("tcp connect");
    tcp.set_read_timeout(Some(WAIT)).expect("read timeout");
    tcp.set_write_timeout(Some(WAIT)).expect("write timeout");
    rustls::StreamOwned::new(connection, tcp)
}

/// Send one raw TLS request and read the whole `Connection: close` response.
/// A write error is tolerated: the body-cap rejection closes while a client
/// that lied about Content-Length may still be writing.
pub(crate) fn raw_exchange(
    endpoint: &ApiEndpoint,
    cert_der: &[u8],
    raw_request: &str,
) -> HttpResponse {
    let mut stream = tls_stream(endpoint, cert_der);
    let _ = stream.write_all(raw_request.as_bytes());
    let _ = stream.flush();
    let mut raw = Vec::new();
    let _ = stream.read_to_end(&mut raw);
    parse_response(&raw)
}

/// Receive one client-thread message while pumping UI drains between
/// polls, exactly as the session loop does every iteration. The channel
/// (and the server's queued counter, where a test needs it) is the
/// ordering barrier; the short sleep is only the poll interval of the
/// bounded wait, never the proof of ordering itself.
pub(crate) fn pumped_recv<T>(app: &mut App, receiver: &std::sync::mpsc::Receiver<T>) -> T {
    let deadline = Instant::now() + WAIT;
    loop {
        app.drain_api_requests();
        match receiver.try_recv() {
            Ok(message) => return message,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                assert!(
                    Instant::now() < deadline,
                    "client thread did not answer in time"
                );
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                panic!("client thread vanished")
            }
        }
    }
}

/// Run one exchange on a client thread while this thread pumps the UI-side
/// drain, exactly as the session loop does every iteration.
pub(crate) fn exchange(server: &mut StartedApp, raw_request: &str) -> HttpResponse {
    let endpoint = server.endpoint.clone();
    let cert_der = server.app.api.cert_der().expect("running cert");
    let raw = raw_request.to_owned();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(raw_exchange(&endpoint, &cert_der, &raw));
    });
    pumped_recv(&mut server.app, &receiver)
}
