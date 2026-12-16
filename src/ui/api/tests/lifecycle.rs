//! Lazy start, the env contract, cert/token rotation and temp-file cleanup
//! on stop and on drop (the panic path drops the owning `App` the same way).

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use super::{TestRequest, WAIT, exchange, started_app, tls_stream};
use crate::ui::api::wire::ServerTimeouts;
use crate::ui::api::{ApiServer, ENV_API_CACERT, ENV_API_TOKEN, ENV_API_URL};

#[test]
fn endpoint_carries_the_env_contract_and_generated_material() {
    let server = started_app();
    let endpoint = &server.endpoint;
    assert_eq!(
        endpoint.base_url,
        format!("https://127.0.0.1:{}", endpoint.port)
    );
    assert_eq!(endpoint.token.len(), 64, "256-bit token, hex encoded");
    assert!(
        endpoint.token.chars().all(|c| c.is_ascii_hexdigit()),
        "token is lowercase hex: {}",
        endpoint.token
    );
    let env = endpoint.environment();
    assert_eq!(env[0], (ENV_API_URL, endpoint.base_url.clone()));
    assert_eq!(env[1], (ENV_API_TOKEN, endpoint.token.clone()));
    assert_eq!(
        env[2],
        (ENV_API_CACERT, endpoint.cacert_path.display().to_string())
    );
    assert_eq!(ENV_API_URL, "BGMRAT_API_URL");
    assert_eq!(ENV_API_TOKEN, "BGMRAT_API_TOKEN");
    assert_eq!(ENV_API_CACERT, "BGMRAT_API_CACERT");

    let cert_pem = std::fs::read_to_string(&endpoint.cacert_path).expect("cert file readable");
    assert!(cert_pem.contains("BEGIN CERTIFICATE"), "{cert_pem}");
    let key_path = server.app.api.key_path().expect("running key path");
    let key_pem = std::fs::read_to_string(&key_path).expect("key file readable");
    assert!(key_pem.contains("PRIVATE KEY"), "{key_pem}");
    assert_ne!(endpoint.cacert_path, key_path);
}

#[test]
fn start_is_lazy_and_idempotent_until_stopped() {
    let directory = tempfile::tempdir().expect("temp dir");
    let (audio, _log) = crate::ui::test_support::RecordingAudio::new();
    let mut app = crate::ui::App::new(Box::new(audio), directory.path());
    assert!(app.api_endpoint().is_none(), "nothing binds at startup");
    let first = app.start_api().expect("first start");
    let second = app.start_api().expect("second start is a no-op");
    assert_eq!(first.base_url, second.base_url);
    assert_eq!(first.token, second.token);
    app.stop_api();
    assert!(app.api_endpoint().is_none());
    let restarted = app.start_api().expect("restart works");
    assert_ne!(restarted.token, first.token, "token rotates per start");
    app.stop_api();
}

#[test]
fn stop_removes_cert_and_key_files() {
    let mut api = ApiServer::new();
    let endpoint = api.start().expect("start");
    let key_path = api.key_path().expect("key path");
    assert!(endpoint.cacert_path.exists());
    assert!(key_path.exists());
    api.stop();
    assert!(
        !endpoint.cacert_path.exists(),
        "cert removed on clean shutdown"
    );
    assert!(!key_path.exists(), "key removed on clean shutdown");
    assert!(!api.is_running());
}

#[test]
fn drop_without_stop_removes_cert_and_key_files() {
    let (cacert_path, key_path) = {
        let mut api = ApiServer::new();
        let endpoint = api.start().expect("start");
        let key_path = api.key_path().expect("key path");
        assert!(endpoint.cacert_path.exists() && key_path.exists());
        (endpoint.cacert_path.clone(), key_path)
        // ApiServer drops here, standing in for App drop on panic unwind.
    };
    assert!(!cacert_path.exists(), "cert removed by drop cleanup");
    assert!(!key_path.exists(), "key removed by drop cleanup");
}

#[test]
fn app_drop_removes_cert_and_key_files() {
    let server = started_app();
    let cacert_path = server.endpoint.cacert_path.clone();
    let key_path = server.app.api.key_path().expect("key path");
    assert!(cacert_path.exists() && key_path.exists());
    drop(server);
    assert!(!cacert_path.exists(), "cert removed when the app drops");
    assert!(!key_path.exists(), "key removed when the app drops");
}

#[test]
fn read_timeout_closes_a_stalled_request_and_the_server_recovers() {
    let mut server = started_app();
    // Restart under test timeouts so the stall fails fast instead of in 10s.
    server.app.stop_api();
    server
        .app
        .api
        .start_with_timeouts(ServerTimeouts {
            read: Duration::from_millis(250),
            write: Duration::from_millis(250),
            reply: Duration::from_secs(5),
            read_budget: Duration::from_millis(250),
        })
        .expect("restart with short timeouts");
    server.endpoint = server.app.api_endpoint().expect("endpoint").clone();

    let mut tcp = TcpStream::connect(("127.0.0.1", server.endpoint.port)).expect("tcp connect");
    tcp.set_read_timeout(Some(Duration::from_millis(200)))
        .expect("client timeout");
    // Headers that never terminate: the server must time the read out.
    tcp.write_all(b"POST /op/list_songs HTTP/1.1\r\nHost: 127.0.0.1:")
        .expect("partial write");
    let deadline = Instant::now() + WAIT;
    let mut closed = false;
    let mut received = Vec::new();
    while Instant::now() < deadline && !closed {
        let mut buf = [0u8; 256];
        match tcp.read(&mut buf) {
            Ok(0) => closed = true,
            Ok(n) => received.extend_from_slice(&buf[..n]),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                server.app.drain_api_requests();
            }
            Err(_) => closed = true,
        }
    }
    assert!(closed, "stalled request was closed: {received:?}");
    assert!(
        !String::from_utf8_lossy(&received).contains("200"),
        "a timed-out request earns no success response"
    );

    // The listener is unharmed and still serves well-formed requests.
    let request = TestRequest::post(&server.endpoint, "list_songs", "{}");
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 200, "{response:?}");
}

#[test]
fn overall_read_budget_closes_a_trickling_request_and_the_server_recovers() {
    // Header bytes arriving faster than the per-recv socket timeout must
    // not reset the clock forever: the overall connection budget closes
    // the connection while the drip is still going.
    let mut server = started_app();
    server.app.stop_api();
    let budget = Duration::from_millis(600);
    server
        .app
        .api
        .start_with_timeouts(ServerTimeouts {
            read: Duration::from_secs(5),
            write: Duration::from_secs(5),
            reply: Duration::from_secs(5),
            read_budget: budget,
        })
        .expect("restart: long recv timeout, short overall budget");
    server.endpoint = server.app.api_endpoint().expect("endpoint").clone();

    let cert_der = server.app.api.cert_der().expect("running cert");
    let endpoint = server.endpoint.clone();
    let (sender, receiver) = std::sync::mpsc::channel();
    let drip_started = Instant::now();
    std::thread::spawn(move || {
        let mut stream = tls_stream(&endpoint, &cert_der);
        // One header byte every 50 ms for ~3 s: always inside the 5 s
        // recv timeout, never completing the header block. The budget
        // (600 ms) must end it long before the drip does.
        let mut failed_after: Option<Duration> = None;
        for _ in 0..60 {
            if stream.write_all(b"P").is_err() {
                failed_after = Some(drip_started.elapsed());
                break;
            }
            let _ = stream.flush();
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = sender.send(failed_after);
    });
    // The drip thread learns of the close from its failing write; bound
    // the wait and keep draining meanwhile.
    let deadline = Instant::now() + WAIT;
    let failed_after = loop {
        server.app.drain_api_requests();
        match receiver.try_recv() {
            Ok(failed_after) => break failed_after,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                assert!(Instant::now() < deadline, "drip thread ended in time");
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => panic!("drip vanished"),
        }
    };
    let failed_after = failed_after.expect("server closed the trickling connection mid-drip");
    assert!(
        failed_after < Duration::from_secs(2),
        "closed by the 600 ms budget, not the drip end: {failed_after:?}"
    );

    let request = TestRequest::post(&server.endpoint, "list_songs", "{}");
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 200, "{response:?}");
}
