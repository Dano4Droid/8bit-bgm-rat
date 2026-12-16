//! Auth, Host/Origin guards, path/method validation, body cap and wire rules.
//! Every rejection must land before the operation layer: the pattern the
//! request tried to rename keeps its name and no undo snapshot appears.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use super::{HttpResponse, TestRequest, WAIT, exchange, started_app, tls_stream};

fn assert_untouched(server: &super::StartedApp) {
    assert_ne!(
        super::pattern_name(server, server.pattern_id),
        "Lead",
        "guarded request never reached the operation layer"
    );
    assert!(
        server.app.undo.is_empty(),
        "no snapshot from a rejected call"
    );
    assert!(!server.app.dirty);
}

fn rename_body(server: &super::StartedApp) -> String {
    format!(
        "{{\"pattern_id\": {}, \"name\": \"Lead\"}}",
        server.pattern_id
    )
}

#[test]
fn missing_and_wrong_tokens_are_rejected_before_dispatch() {
    let mut server = started_app();
    for authorization in [
        None,
        Some("Bearer wrong-token".to_owned()),
        Some("Basic abc".to_owned()),
        Some("Bearer".to_owned()),
    ] {
        let mut request =
            TestRequest::post(&server.endpoint, "rename_pattern", rename_body(&server));
        request.authorization = authorization;
        let response = exchange(&mut server, &request.render());
        assert_eq!(response.status, 401, "{response:?}");
        assert_eq!(response.error_code(), "unauthorized");
        assert_untouched(&server);
    }
}

#[test]
fn bad_hosts_are_rejected_before_dispatch() {
    let mut server = started_app();
    let port = server.endpoint.port;
    for host in [
        None,
        Some(format!("evil.example:{port}")),
        Some("127.0.0.1".to_owned()),
        Some(format!("127.0.0.1:{}", port + 1)),
        Some(format!("LOCALHOST:{port}")),
        Some(format!("[::1]:{port}")),
    ] {
        let mut request =
            TestRequest::post(&server.endpoint, "rename_pattern", rename_body(&server));
        request.host = host.clone();
        let response = exchange(&mut server, &request.render());
        assert_eq!(response.status, 403, "{host:?}: {response:?}");
        assert_eq!(response.error_code(), "forbidden");
        assert_untouched(&server);
    }
    // The other accepted Host spelling reaches the operation.
    let mut request = TestRequest::post(&server.endpoint, "rename_pattern", rename_body(&server));
    request.host = Some(format!("localhost:{port}"));
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 200);
    assert_eq!(super::pattern_name(&server, server.pattern_id), "Lead");
}

#[test]
fn bad_origins_are_rejected_and_good_ones_pass() {
    let mut server = started_app();
    let port = server.endpoint.port;
    for origin in [
        format!("https://evil.example:{port}"),
        format!("http://127.0.0.1:{port}"),
        "https://127.0.0.1".to_owned(),
        format!("https://127.0.0.1:{port}/"),
        "null".to_owned(),
    ] {
        let mut request =
            TestRequest::post(&server.endpoint, "rename_pattern", rename_body(&server));
        request.origin = Some(origin.clone());
        let response = exchange(&mut server, &request.render());
        assert_eq!(response.status, 403, "{origin}: {response:?}");
        assert_eq!(response.error_code(), "forbidden");
        assert_untouched(&server);
    }
    let mut request = TestRequest::post(&server.endpoint, "rename_pattern", rename_body(&server));
    request.origin = Some(format!("https://localhost:{port}"));
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 200);
    assert_eq!(super::pattern_name(&server, server.pattern_id), "Lead");
}

#[test]
fn guard_order_is_auth_then_host_then_origin_then_dispatch() {
    let mut server = started_app();
    let mut request = TestRequest::post(&server.endpoint, "no_such_operation", "{}");
    request.authorization = Some("Bearer wrong".to_owned());
    request.host = Some("evil.example:1".to_owned());
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 401, "auth is checked first: {response:?}");

    let mut request = TestRequest::post(&server.endpoint, "no_such_operation", "{}");
    request.host = Some("evil.example:1".to_owned());
    request.origin = Some("https://evil.example".to_owned());
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 403);
    assert!(
        response.json()["error"]["message"]
            .as_str()
            .expect("message")
            .contains("Host"),
        "host is checked before origin: {response:?}"
    );
}

#[test]
fn unknown_operations_and_bad_paths_are_structured_errors() {
    let mut server = started_app();
    let cases: [(&str, &str, u16, &str); 7] = [
        ("POST", "/op/no_such_operation", 404, "unknown_operation"),
        ("POST", "/op/List_Songs", 404, "unknown_operation"),
        ("POST", "/op/", 404, "not_found"),
        ("POST", "/op/list_songs/extra", 404, "not_found"),
        ("POST", "/op/list_songs?verbose=1", 404, "not_found"),
        ("POST", "/other", 404, "not_found"),
        ("GET", "/op/list_songs", 405, "method_not_allowed"),
    ];
    for (method, path, status, code) in cases {
        let mut request = TestRequest::post(&server.endpoint, "list_songs", "{}");
        request.method = method.to_owned();
        request.path = path.to_owned();
        let response = exchange(&mut server, &request.render());
        assert_eq!(response.status, status, "{method} {path}: {response:?}");
        assert_eq!(response.error_code(), code, "{method} {path}");
    }
}

#[test]
fn malformed_bodies_fail_validation_before_dispatch() {
    let mut server = started_app();
    for body in [
        "not json".to_owned(),
        "[1, 2, 3]".to_owned(),
        "{\"pattern_id\": \"1\", \"name\": \"Lead\"}".to_owned(),
        "{\"pattern_id\": -1, \"name\": \"Lead\"}".to_owned(),
        "{\"pattern_id\": 1.5, \"name\": \"Lead\"}".to_owned(),
        "{\"name\": \"Lead\"}".to_owned(),
        "{\"pattern_id\": 1}".to_owned(),
    ] {
        let request = TestRequest::post(&server.endpoint, "rename_pattern", body.clone());
        let response = exchange(&mut server, &request.render());
        assert_eq!(response.status, 400, "{body}: {response:?}");
        assert_eq!(response.error_code(), "validation_failed", "{body}");
        assert_untouched(&server);
    }
}

#[test]
fn empty_body_is_not_a_json_object() {
    let mut server = started_app();
    let request = TestRequest::post(&server.endpoint, "list_songs", "");
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");
}

#[test]
fn chunked_transfer_encoding_is_rejected() {
    let mut server = started_app();
    let mut request = TestRequest::post(&server.endpoint, "list_songs", "{}");
    request.content_length = None;
    request.extra_headers = vec![("Transfer-Encoding".into(), "chunked".into())];
    // Render without the automatic Content-Length line.
    let raw = request
        .render()
        .replace(&format!("Content-Length: {}\r\n", request.body.len()), "");
    let response = exchange(&mut server, &raw);
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");
}

#[test]
fn body_cap_rejects_over_1_mib_and_accepts_exactly_1_mib() {
    let mut server = started_app();
    let mut request = TestRequest::post(&server.endpoint, "list_songs", "{}");
    request.content_length = Some(1024 * 1024 + 1);
    request.send_body = false;
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 413, "{response:?}");
    assert_eq!(response.error_code(), "payload_too_large");

    let padding = 1024 * 1024 - "{\"pad\":\"\"}".len();
    let body = format!("{{\"pad\":\"{}\"}}", "a".repeat(padding));
    assert_eq!(body.len(), 1024 * 1024);
    let request = TestRequest::post(&server.endpoint, "list_songs", body);
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 200, "{response:?}");
    assert_eq!(response.json()["ok"], true);
}

#[test]
fn responses_carry_connection_close_and_exact_content_length() {
    let mut server = started_app();
    let request = TestRequest::post(&server.endpoint, "list_songs", "{}");
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 200);
    assert_eq!(response.header("Connection"), Some("close"));
    let declared: usize = response
        .header("Content-Length")
        .expect("length header")
        .parse()
        .expect("numeric length");
    assert_eq!(declared, response.body.len());
    assert_eq!(response.header("Content-Type"), Some("application/json"));
}

#[test]
fn expect_100_continue_gets_an_interim_response_before_the_body() {
    let mut server = started_app();
    let endpoint = server.endpoint.clone();
    let cert_der = server.app.api.cert_der().expect("running cert");
    let headers = {
        let mut request = TestRequest::post(&endpoint, "rename_pattern", rename_body(&server));
        request.extra_headers = vec![("Expect".into(), "100-continue".into())];
        request.send_body = false;
        (request.render(), request.body.clone())
    };
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut stream = tls_stream(&endpoint, &cert_der);
        stream
            .write_all(headers.0.as_bytes())
            .expect("headers written");
        // Read exactly one interim header block before sending the body.
        let mut interim = Vec::new();
        let mut byte = [0u8; 1];
        while !interim.ends_with(b"\r\n\r\n") {
            stream.read_exact(&mut byte).expect("interim readable");
            interim.push(byte[0]);
        }
        let interim = String::from_utf8(interim).expect("interim utf8");
        assert!(interim.contains("100 Continue"), "{interim:?}");
        stream
            .write_all(headers.1.as_bytes())
            .expect("body written");
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).expect("final readable");
        let _ = sender.send(super::parse_response(&raw));
    });
    let response: HttpResponse = super::pumped_recv(&mut server.app, &receiver);
    assert_eq!(response.status, 200, "{response:?}");
    assert_eq!(super::pattern_name(&server, server.pattern_id), "Lead");
}

#[test]
fn plain_http_never_gets_an_operation_response() {
    let server = started_app();
    let mut tcp = TcpStream::connect(("127.0.0.1", server.endpoint.port)).expect("tcp connect");
    tcp.set_read_timeout(Some(Duration::from_secs(3)))
        .expect("timeout");
    tcp.write_all(
        TestRequest::post(&server.endpoint, "list_songs", "{}")
            .render()
            .as_bytes(),
    )
    .expect("plain write");
    let mut received = Vec::new();
    let deadline = Instant::now() + WAIT;
    loop {
        match tcp.read(&mut [0u8; 512]) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                received.extend_from_slice(&[0u8; 512][..n]);
                if Instant::now() >= deadline {
                    break;
                }
            }
        }
    }
    let text = String::from_utf8_lossy(&received);
    assert!(
        !text.contains("\"ok\":true"),
        "plaintext got no envelope: {text:?}"
    );
    assert!(
        !text.contains("200 OK"),
        "plaintext got no success: {text:?}"
    );
}
