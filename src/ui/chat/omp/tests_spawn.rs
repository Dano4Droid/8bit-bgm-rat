//! OmpRunner process behaviour against a compiled fake omp binary:
//! real spawn, pipes, env/cwd/argv delivery, event streaming, exit
//! mapping, and stop/drop kill-and-reap proof via the child's pid.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::OmpRunner;
use crate::ui::api::API_CLI_SOURCE;
use crate::ui::chat::runner::{ChatEvent, ChatRequest, ChatRunner, RunnerAvailability};

const FAKE_SOURCE: &str = r##"use std::io::Write;
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") {
        println!("omp/19.7.0");
        return;
    }
    if let Ok(p) = std::env::var("FAKE_OMP_PIDFILE") {
        let _ = std::fs::write(&p, std::process::id().to_string());
    }
    let cli = std::env::var("BGMRAT_API_CLI").unwrap_or_default();
    let cli_read = std::fs::read(&cli);
    let cli_bytes = cli_read.as_deref().unwrap_or_default();
    if let Ok(p) = std::env::var("FAKE_OMP_COPYFILE") {
        let _ = std::fs::write(&p, cli_bytes);
    }
    if let Ok(p) = std::env::var("FAKE_OMP_INFOFILE") {
        let cwd = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default();
        let api = std::env::var("BGMRAT_API_URL").unwrap_or_default();
        let _ = std::fs::write(&p, format!("args:\n{}\ncwd={}\napi={}\ncli={}\ncli_size={}\ncli_hash={:016x}\ncli_exists={}\n", args.join("\n"), cwd, api, cli, cli_bytes.len(), fnv1a(cli_bytes), cli_read.is_ok()));
    }
    let mode = std::env::var("FAKE_OMP_MODE").unwrap_or_default();
    match mode.as_str() {
        "hang" => loop { std::thread::sleep(std::time::Duration::from_secs(30)); },
        "exit3" => { eprintln!("cost limit reached"); std::process::exit(3); }
        "credential" => { eprintln!("401 Unauthorized: invalid API key"); std::process::exit(1); }
        "noise" => {
            for i in 0..60 { eprintln!("noise line {i}"); }
            eprintln!("final boom");
            std::process::exit(2);
        }
        _ => {
            println!("{}", r#"{"type":"session","version":3,"id":"fake"}"#);
            println!("{}", r#"{"type":"message_update","assistantMessageEvent":{"type":"text_delta","contentIndex":0,"delta":"Hel"}}"#);
            println!("{}", r#"{"type":"message_update","assistantMessageEvent":{"type":"text_delta","contentIndex":0,"delta":"lo"}}"#);
            println!("{}", r#"{"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"Hello"}],"stopReason":"stop","usage":{"input":10,"output":5,"totalTokens":15,"cost":{"total":0.001}}}}"#);
            println!("{}", r#"{"type":"agent_end","messages":[],"isTerminal":true,"yielded":true}"#);
            let _ = std::io::stdout().flush();
        }
    }
}
"##;

/// Compile the fake omp binary once for every test in this module.
pub(super) fn fake_omp() -> PathBuf {
    static FAKE: LazyLock<PathBuf> = LazyLock::new(|| {
        let dir = std::env::temp_dir().join(format!("bgmrat-fake-omp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("fake omp dir");
        let source = dir.join("fake_omp.rs");
        std::fs::write(&source, FAKE_SOURCE).expect("fake omp source");
        let exe = dir.join(if cfg!(windows) {
            "fake-omp.exe"
        } else {
            "fake-omp"
        });
        let status = std::process::Command::new("rustc")
            .arg("-O")
            .arg(&source)
            .arg("-o")
            .arg(&exe)
            .status()
            .expect("rustc must be available to build the fake omp binary");
        assert!(status.success(), "fake omp compile failed");
        exe
    });
    FAKE.clone()
}

/// The same FNV-1a the fake computes over the script it was handed.
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// The value of one `key=value` line in the fake's info file.
pub(super) fn info_value<'a>(info: &'a str, key: &str) -> &'a str {
    let prefix = format!("{key}=");
    info.lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .unwrap_or_else(|| panic!("info file missing {key}:\n{info}"))
}

/// Assert the fake was handed a byte-identical CLI at
/// `BGMRAT_API_CLI`; returns the run directory holding it. The fake
/// read, hashed, and copied the script out before doing anything
/// else, in every mode, so this works for completed runs and for
/// runs still hanging.
pub(super) fn assert_cli_materialized(directory: &Path, info: &str) -> PathBuf {
    let cli_path = PathBuf::from(info_value(info, "cli"));
    assert_eq!(
        cli_path.file_name().expect("cli file name"),
        "bgmrat_api.py"
    );
    assert_eq!(info_value(info, "cli_exists"), "true", "{info}");
    assert_eq!(
        info_value(info, "cli_size"),
        API_CLI_SOURCE.len().to_string(),
        "{info}"
    );
    assert_eq!(
        info_value(info, "cli_hash"),
        format!("{:016x}", fnv1a(API_CLI_SOURCE.as_bytes())),
        "{info}"
    );
    let copied = std::fs::read(directory.join("cli-copy.py")).expect("cli copy");
    assert_eq!(
        copied,
        API_CLI_SOURCE.as_bytes(),
        "materialized bytes differ"
    );
    cli_path.parent().expect("run directory").to_path_buf()
}

/// Poll until `path` is gone (directory removal can lag thread joins
/// on Windows while handles close).
pub(super) fn wait_until_gone(runner: &mut OmpRunner, path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while path.exists() {
        let _ = runner.poll_events();
        assert!(Instant::now() < deadline, "{} leaked", path.display());
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub(super) fn test_request(directory: &Path, mode: Option<&str>) -> ChatRequest {
    // No BGMRAT_API_CLI pair here: the runner injects it at spawn.
    let mut env = vec![
        (
            "BGMRAT_API_URL".to_owned(),
            "https://127.0.0.1:1".to_owned(),
        ),
        (
            "FAKE_OMP_INFOFILE".to_owned(),
            directory.join("info.txt").display().to_string(),
        ),
        (
            "FAKE_OMP_PIDFILE".to_owned(),
            directory.join("pid.txt").display().to_string(),
        ),
        (
            "FAKE_OMP_COPYFILE".to_owned(),
            directory.join("cli-copy.py").display().to_string(),
        ),
    ];
    if let Some(mode) = mode {
        env.push(("FAKE_OMP_MODE".to_owned(), mode.to_owned()));
    }
    ChatRequest {
        prompt: "say hello".to_owned(),
        argv: crate::ui::chat::runner::runner_argv(
            "say hello",
            Some("123e4567-e89b-42d3-a456-426614174000"),
        ),
        cwd: directory.to_path_buf(),
        env,
        addendum: "ADDENDUM SENTINEL\n".to_owned(),
    }
}

/// Poll events until `done` accepts the collected vec or the deadline
/// passes (bounded; the fake processes finish promptly).
fn collect_until(runner: &mut OmpRunner, done: impl Fn(&[ChatEvent]) -> bool) -> Vec<ChatEvent> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut events = Vec::new();
    while Instant::now() < deadline {
        events.extend(runner.poll_events());
        if done(&events) {
            return events;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    events
}

pub(super) fn wait_for_file(path: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(text) = std::fs::read_to_string(path) {
            return text;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {path:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(windows)]
pub(super) fn pid_alive(pid: u32) -> bool {
    let output = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .expect("tasklist runs");
    let text = String::from_utf8_lossy(&output.stdout);
    text.contains(&pid.to_string())
}

#[cfg(not(windows))]
pub(super) fn pid_alive(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub(super) fn assert_pid_dead(pid: u32) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if !pid_alive(pid) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("process {pid} still alive after kill/reap");
}

fn error_message(events: &[ChatEvent]) -> &str {
    events
        .iter()
        .find_map(|event| match event {
            ChatEvent::Error(message) => Some(message.as_str()),
            _ => None,
        })
        .expect("error event")
}

#[test]
fn probe_reports_the_fake_binary_version() {
    let mut runner = OmpRunner::with_executable(fake_omp());
    runner.begin_probe();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match runner.poll_availability() {
            RunnerAvailability::Available { version, outdated } => {
                assert_eq!(version, "19.7.0");
                assert!(!outdated);
                return;
            }
            other => {
                assert!(Instant::now() < deadline, "probe never landed: {other:?}");
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

#[test]
fn spawn_failure_surfaces_instead_of_starting_a_run() {
    let dir = TempDir::new().expect("tempdir");
    let mut runner = OmpRunner::with_executable(dir.path().join("no-such-omp.exe"));
    let error = runner
        .start(&test_request(dir.path(), None))
        .expect_err("missing binary must fail to start");
    assert!(error.contains("Could not start omp"), "{error}");
    assert!(runner.poll_events().is_empty());
}

#[test]
fn fake_run_streams_events_env_cwd_and_argv_then_cleans_the_run_directory() {
    let dir = TempDir::new().expect("tempdir");
    let mut runner = OmpRunner::with_executable(fake_omp());
    runner
        .start(&test_request(dir.path(), None))
        .expect("fake run starts");
    let events = collect_until(&mut runner, |events| {
        events.iter().any(|e| matches!(e, ChatEvent::AgentEnd))
    });
    let text: String = events
        .iter()
        .filter_map(|event| match event {
            ChatEvent::TextDelta(delta) => Some(delta.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(text, "Hello");
    assert!(events.iter().any(|event| matches!(
        event,
        ChatEvent::MessageEnd { text } if text == "Hello"
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        ChatEvent::Usage(usage) if usage.input == 10 && usage.output == 5 && usage.total_tokens == 15
    )));

    let info = wait_for_file(&dir.path().join("info.txt"));
    for expected in [
        "-p",
        "--mode",
        "json",
        "--session-id",
        "123e4567-e89b-42d3-a456-426614174000",
        "--approval-mode",
        "yolo",
        "--append-system-prompt",
        "say hello",
    ] {
        assert!(info.contains(expected), "argv missing {expected}:\n{info}");
    }
    assert!(
        !info.contains("--no-session"),
        "enabled runs carry no stateless flag:\n{info}"
    );
    // The prompt is the last argv element.
    let args_section = info.split("cwd=").next().expect("info sections");
    assert!(args_section.trim_end().ends_with("say hello"), "{info}");
    assert!(
        info.contains(&format!("cwd={}", dir.path().display())),
        "{info}"
    );
    assert!(
        info.contains("api=https://127.0.0.1:1"),
        "env reached child:\n{info}"
    );

    // The runner-injected CLI variable names a file that existed for
    // the whole run, byte-identical to the embedded source.
    let run_directory = assert_cli_materialized(dir.path(), &info);

    // The addendum shares that run directory, removed once the run's
    // threads are reaped (poll drives that cleanup).
    let addendum_line = info
        .lines()
        .position(|line| line == "--append-system-prompt")
        .and_then(|index| info.lines().nth(index + 1))
        .expect("addendum path in argv");
    let addendum_path = PathBuf::from(addendum_line);
    assert_eq!(
        addendum_path.file_name().expect("addendum name"),
        "addendum.md"
    );
    assert_eq!(
        addendum_path.parent().expect("addendum parent"),
        run_directory.as_path()
    );
    wait_until_gone(&mut runner, &run_directory);
}

#[test]
fn fake_exit3_surfaces_the_cost_cap_message() {
    let dir = TempDir::new().expect("tempdir");
    let mut runner = OmpRunner::with_executable(fake_omp());
    runner
        .start(&test_request(dir.path(), Some("exit3")))
        .expect("fake run starts");
    let events = collect_until(&mut runner, |events| {
        events.iter().any(|e| matches!(e, ChatEvent::Error(_)))
    });
    let message = error_message(&events);
    assert!(message.contains("cost limit"), "{message}");
    assert!(!events.iter().any(|e| matches!(e, ChatEvent::AgentEnd)));
}

#[test]
fn fake_credential_failure_gets_the_credential_hint() {
    let dir = TempDir::new().expect("tempdir");
    let mut runner = OmpRunner::with_executable(fake_omp());
    runner
        .start(&test_request(dir.path(), Some("credential")))
        .expect("fake run starts");
    let events = collect_until(&mut runner, |events| {
        events.iter().any(|e| matches!(e, ChatEvent::Error(_)))
    });
    assert!(error_message(&events).contains("credential"));
}

#[test]
fn fake_stderr_tail_shows_only_the_last_lines_on_failure() {
    let dir = TempDir::new().expect("tempdir");
    let mut runner = OmpRunner::with_executable(fake_omp());
    runner
        .start(&test_request(dir.path(), Some("noise")))
        .expect("fake run starts");
    let events = collect_until(&mut runner, |events| {
        events.iter().any(|e| matches!(e, ChatEvent::Error(_)))
    });
    let message = error_message(&events);
    assert!(message.contains("final boom"), "{message}");
    assert!(!message.contains("noise line 0\n"), "{message}");
}
