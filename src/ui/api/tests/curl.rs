//! The real Windows `curl.exe` (Schannel) against the generated cert:
//! `--cacert` success, token rejection and the documented `-k` fallback
//! (ticket 01 spike findings, re-proven against rcgen material).

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::json;

use super::{StartedApp, WAIT, started_app};

fn curl_exe() -> PathBuf {
    let system_root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let candidate = PathBuf::from(system_root).join("System32").join("curl.exe");
    if candidate.exists() {
        candidate
    } else {
        PathBuf::from("curl.exe")
    }
}

/// Run curl.exe to completion while pumping UI drains, like the session loop.
fn run_curl(server: &mut StartedApp, args: &[String]) -> (bool, String) {
    let mut child: Child = Command::new(curl_exe())
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("curl.exe spawns");
    let deadline = Instant::now() + WAIT;
    // Polling the child is the wait itself (no channel exists for a process
    // exit); drains keep the API answered meanwhile.
    let success = loop {
        server.app.drain_api_requests();
        match child.try_wait().expect("curl status") {
            Some(status) => break status.success(),
            None => {
                assert!(Instant::now() < deadline, "curl.exe hung: {args:?}");
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    };
    let output = child.wait_with_output().expect("curl output");
    (
        success,
        String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

fn curl_post(
    server: &mut StartedApp,
    endpoint: &super::ApiEndpoint,
    token: &str,
    use_cacert: bool,
    operation: &str,
    body: &str,
) -> (bool, u16, serde_json::Value) {
    let mut args: Vec<String> = vec!["-sS".into()];
    if use_cacert {
        args.push("--cacert".into());
        args.push(endpoint.cacert_path.display().to_string());
    } else {
        args.push("-k".into());
    }
    args.extend([
        "-H".into(),
        format!("Authorization: Bearer {token}"),
        "-H".into(),
        "Content-Type: application/json".into(),
        "--data-binary".into(),
        body.to_owned(),
        "-w".into(),
        "\n__HTTP_STATUS__%{http_code}".into(),
        format!("{}/op/{operation}", endpoint.base_url),
    ]);
    let (success, stdout) = run_curl(server, &args);
    let (body_text, status_text) = stdout
        .rsplit_once("__HTTP_STATUS__")
        .unwrap_or_else(|| panic!("curl wrote a status marker: {stdout:?}"));
    let status: u16 = status_text
        .trim()
        .parse()
        .unwrap_or_else(|_| panic!("status parses: {status_text:?}"));
    let parsed = serde_json::from_str(body_text.trim())
        .unwrap_or_else(|e| panic!("curl body is JSON ({e}): {body_text:?}"));
    (success, status, parsed)
}

#[test]
fn curl_exe_with_cacert_calls_list_songs() {
    let mut server = started_app();
    let endpoint = server.endpoint.clone();
    let (success, status, body) = curl_post(
        &mut server,
        &endpoint,
        &endpoint.token,
        true,
        "list_songs",
        "{}",
    );
    assert!(success, "curl.exe exit 0 with --cacert");
    assert_eq!(status, 200);
    assert_eq!(body["ok"], true);
    assert!(body["result"]["songs"].is_array());
}

#[test]
fn curl_exe_with_cacert_mutates_and_rejects_a_wrong_token() {
    let mut server = started_app();
    let endpoint = server.endpoint.clone();
    let id = server.pattern_id;
    let body = json!({ "pattern_id": id, "name": "Lead" }).to_string();

    let (success, status, parsed) = curl_post(
        &mut server,
        &endpoint,
        "wrong-token",
        true,
        "rename_pattern",
        &body,
    );
    assert!(success, "curl exits 0 without -f even on a 401");
    assert_eq!(status, 401);
    assert_eq!(parsed["ok"], false);
    assert_eq!(parsed["error"]["code"], "unauthorized");
    assert_ne!(super::pattern_name(&server, id), "Lead");

    let (success, status, parsed) = curl_post(
        &mut server,
        &endpoint,
        &endpoint.token,
        true,
        "rename_pattern",
        &body,
    );
    assert!(success);
    assert_eq!(status, 200, "{parsed}");
    assert_eq!(parsed["result"]["name"], "Lead");
    assert_eq!(super::pattern_name(&server, id), "Lead");
}

#[test]
fn curl_exe_k_fallback_still_requires_the_token() {
    let mut server = started_app();
    let endpoint = server.endpoint.clone();
    let (success, status, body) = curl_post(
        &mut server,
        &endpoint,
        &endpoint.token,
        false,
        "list_songs",
        "{}",
    );
    assert!(success, "curl.exe -k exit 0");
    assert_eq!(status, 200);
    assert_eq!(body["ok"], true);

    let (success, status, body) = curl_post(
        &mut server,
        &endpoint,
        "wrong-token",
        false,
        "list_songs",
        "{}",
    );
    assert!(success);
    assert_eq!(status, 401);
    assert_eq!(body["error"]["code"], "unauthorized");
}
