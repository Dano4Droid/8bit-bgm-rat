//! CLI delivery tests: the embedded Python module's `READ_OPS`
//! drift extraction, and the Python suite itself run under
//! `cargo test` when a qualifying interpreter exists.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::{WAIT, started_app};
use crate::ui::api::cli::read_ops_names;
use crate::ui::api::{API_CLI_SOURCE, ENV_API_CLI, operation_names};

#[test]
fn read_ops_extraction_reads_the_single_line_literal() {
    let source = "READ_OPS = (\"get_song\", \"get_library\")\nother = 1\n";
    assert_eq!(read_ops_names(source), ["get_song", "get_library"]);
    assert!(read_ops_names("READ_OPS = ()\n").is_empty());
}

#[test]
fn embedded_read_ops_are_real_operations() {
    // Exactly one single-line literal, one-directional by
    // construction: every declared name exists in the API, and the
    // tuple is non-empty now the shaped reads name it.
    let declarations: Vec<&str> = API_CLI_SOURCE
        .lines()
        .filter(|line| line.starts_with("READ_OPS = ("))
        .collect();
    assert_eq!(declarations.len(), 1, "one READ_OPS literal");
    assert!(
        declarations[0].ends_with(")"),
        "READ_OPS stays on one line: {}",
        declarations[0]
    );
    let names = read_ops_names(API_CLI_SOURCE);
    assert!(!names.is_empty(), "READ_OPS names the shaped reads");
    let operations = operation_names();
    for name in names {
        assert!(
            operations.iter().any(|operation| *operation == name),
            "READ_OPS names {name}, which is not an API operation"
        );
    }
}

/// Whether `--version` output reports a Python 3.x release.
fn is_python3_version_output(text: &str) -> bool {
    let Some(rest) = text.split("Python ").nth(1) else {
        return false;
    };
    let version: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    version
        .split('.')
        .next()
        .and_then(|major| major.parse::<u32>().ok())
        == Some(3)
}

/// The test count unittest reported (`Ran N tests in ...`), if any.
fn ran_test_count(output: &str) -> Option<usize> {
    let start = output.rfind("Ran ")? + "Ran ".len();
    let digits: String = output[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn interpreter_version(command: &str, prefix: &[&str]) -> Option<String> {
    let output = Command::new(command)
        .args(prefix)
        .arg("--version")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Some(text)
}

#[test]
fn python_suite_runs_when_a_python3_interpreter_exists() {
    // Probe order is machine fact: `python` (3.15.1 here), then
    // `py -3`; `python3` alone is a Store stub and never probed.
    let interpreter = [("python", Vec::new()), ("py", vec!["-3"])]
        .into_iter()
        .find(|(command, prefix)| {
            interpreter_version(command, prefix)
                .is_some_and(|text| is_python3_version_output(&text))
        });
    let Some((command, prefix)) = interpreter else {
        // No qualifying interpreter: the suite is skipped, not failed.
        return;
    };
    // Two files by behavior family: delivery/op + shaped reads. Each
    // must run a non-zero number of tests so an empty run cannot pass.
    let tests_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/api/tests");
    for name in ["test_bgmrat_api.py", "test_song_reads.py"] {
        let test_file = tests_dir.join(name);
        assert!(test_file.is_file(), "python suite at {test_file:?}");
        let output = Command::new(command)
            .args(&prefix)
            .arg("-B")
            .arg(&test_file)
            .output()
            .expect("python suite runs");
        let mut combined = String::from_utf8_lossy(&output.stdout).into_owned();
        combined.push_str(&String::from_utf8_lossy(&output.stderr));
        assert!(
            output.status.success(),
            "python suite {name} failed:\n{combined}"
        );
        let count = ran_test_count(&combined)
            .unwrap_or_else(|| panic!("unittest reported no test count:\n{combined}"));
        assert!(count > 0, "python suite {name} ran zero tests:\n{combined}");
    }
}

/// The ignored live proof: the real `ApiServer` (started through the
/// app's lazy seam) serves a `song` read to the materialized CLI
/// subprocess, driven with that server's own endpoint environment
/// plus `BGMRAT_API_CLI`. Owns its server and temp files and needs no
/// ambient endpoint variables; drain-pumped while the child runs,
/// exactly as the session loop and the curl tests do.
#[test]
#[ignore = "live API CLI proof: run with --ignored; needs a Python 3 interpreter (python, then py -3)"]
fn live_cli_song_read_succeeds_against_the_real_server() {
    // Probe order is the machine fact from the suite test above;
    // explicitly un-ignored, a missing interpreter fails loudly
    // rather than passing vacuously (the live-omp pattern).
    let interpreter = [("python", Vec::new()), ("py", vec!["-3"])]
        .into_iter()
        .find(|(command, prefix)| {
            interpreter_version(command, prefix)
                .is_some_and(|text| is_python3_version_output(&text))
        });
    let Some((command, prefix)) = interpreter else {
        panic!("no Python 3 interpreter answers (probed python, then py -3)");
    };

    let mut server = started_app();
    let directory = tempfile::tempdir().expect("cli temp dir");
    let cli_path = directory.path().join("bgmrat_api.py");
    std::fs::write(&cli_path, API_CLI_SOURCE).expect("cli written");

    let mut command = Command::new(command);
    command
        .args(&prefix)
        .arg(&cli_path)
        .arg("song")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (name, value) in server.endpoint.environment() {
        command.env(name, value);
    }
    command.env(ENV_API_CLI, &cli_path);
    let mut child = command.spawn().expect("cli spawns");

    // Polling the child is the wait itself (no channel exists for a
    // process exit); drains keep the API answered meanwhile.
    let deadline = Instant::now() + WAIT;
    loop {
        server.app.drain_api_requests();
        match child.try_wait().expect("cli status") {
            Some(_) => break,
            None => {
                assert!(Instant::now() < deadline, "cli song read hung");
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
    let output = child.wait_with_output().expect("cli output");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        output.status.success(),
        "cli song read exits {}: stdout={stdout} stderr={stderr}",
        output.status
    );
    // The started app is save-less and clean, with one default-layout
    // pattern, so the shaped read is known independently of the CLI.
    assert!(stdout.contains("file - (clean)"), "stdout:\n{stdout}");
    assert!(stdout.contains("playback loop="), "stdout:\n{stdout}");
    assert!(
        stdout.lines().any(|line| line.starts_with("id name")
            && line.contains("spans")
            && line.contains("layout")),
        "stdout:\n{stdout}"
    );
    assert!(stdout.contains(" default"), "stdout:\n{stdout}");
    assert!(stdout.contains("arrangement:"), "stdout:\n{stdout}");
    assert!(stdout.contains("generator: seed="), "stdout:\n{stdout}");
}
