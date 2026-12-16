//! Pure OmpRunner seams: binary resolution order and shim
//! rejection, version parsing against the supported floor, spawn
//! argv construction, and exit-code/stderr message mapping. Process
//! behaviour lives in `tests_spawn`; the live run in `tests_live`.

use std::ffi::OsString;
use std::path::Path;

use tempfile::TempDir;

use super::resolve::{parse_omp_version, resolve_omp_binary, version_is_outdated};
use super::spawn_argv;
use super::threads::exit_error_message;

#[test]
fn resolution_prefers_env_then_local_appdata_then_path_exe() {
    let dir = TempDir::new().expect("tempdir");
    let local = dir.path().join("local");
    std::fs::create_dir_all(local.join("omp")).expect("local omp dir");
    std::fs::write(local.join("omp").join("omp.exe"), b"x").expect("local exe");
    let on_path = dir.path().join("path");
    std::fs::create_dir_all(&on_path).expect("path dir");
    std::fs::write(on_path.join("omp.exe"), b"x").expect("path exe");
    let path_var = OsString::from(on_path.as_os_str());

    let env_exe = dir.path().join("elsewhere").join("custom.exe");
    let resolved = resolve_omp_binary(
        None,
        Some(&OsString::from(env_exe.as_os_str())),
        Some(&local),
        Some(&path_var),
    )
    .expect("env override resolves");
    assert_eq!(resolved, env_exe);

    let resolved =
        resolve_omp_binary(None, None, Some(&local), Some(&path_var)).expect("local resolves");
    assert_eq!(resolved, local.join("omp").join("omp.exe"));

    let resolved = resolve_omp_binary(None, None, None, Some(&path_var)).expect("path resolves");
    assert_eq!(resolved, on_path.join("omp.exe"));
}

#[test]
fn resolution_rejects_shims_and_reports_not_found() {
    let dir = TempDir::new().expect("tempdir");
    let shim_dir = dir.path().join("shim");
    std::fs::create_dir_all(&shim_dir).expect("shim dir");
    std::fs::write(shim_dir.join("omp.cmd"), b"x").expect("shim");
    let path_var = OsString::from(shim_dir.as_os_str());

    let error = resolve_omp_binary(None, None, None, Some(&path_var)).expect_err("shim rejected");
    assert!(error.contains("BGMRAT_OMP_BIN"), "{error}");
    assert!(error.contains("omp.cmd"), "{error}");

    let error = resolve_omp_binary(
        None,
        Some(&OsString::from(dir.path().join("omp.bat").as_os_str())),
        None,
        None,
    )
    .expect_err("env shim rejected");
    assert!(error.contains("BGMRAT_OMP_BIN"), "{error}");

    let error = resolve_omp_binary(None, None, None, None).expect_err("missing rejected");
    assert!(error.contains("BGMRAT_OMP_BIN"), "{error}");
}

#[test]
fn version_parsing_and_the_outdated_floor() {
    assert_eq!(parse_omp_version("omp/19.7.0\n"), Some((19, 7, 0)));
    assert_eq!(parse_omp_version("version 19.4"), Some((19, 4, 0)));
    assert_eq!(parse_omp_version("no numbers here"), None);
    assert!(version_is_outdated((19, 4, 0)));
    assert!(version_is_outdated((18, 9, 9)));
    assert!(!version_is_outdated((19, 4, 1)));
    assert!(!version_is_outdated((19, 7, 0)));
}

#[test]
fn spawn_argv_inserts_the_addendum_flag_before_the_positional_prompt() {
    let argv = spawn_argv(
        Path::new("C:/tools/omp.exe"),
        &crate::ui::chat::runner::runner_argv(
            "hello there",
            Some("123e4567-e89b-42d3-a456-426614174000"),
        ),
        Path::new("C:/tmp/addendum.md"),
    );
    assert_eq!(
        argv,
        [
            "C:/tools/omp.exe",
            "-p",
            "--mode",
            "json",
            "--session-id",
            "123e4567-e89b-42d3-a456-426614174000",
            "--approval-mode",
            "yolo",
            "--append-system-prompt",
            "C:/tmp/addendum.md",
            "hello there",
        ]
    );
}

#[test]
fn runner_argv_without_a_session_id_stays_stateless() {
    let argv = crate::ui::chat::runner::runner_argv("hello there", None);
    assert_eq!(
        argv,
        [
            "omp",
            "-p",
            "--mode",
            "json",
            "--no-session",
            "--approval-mode",
            "yolo",
            "hello there",
        ]
    );
}

#[test]
fn exit_mapping_covers_success_cost_cap_credentials_and_plain_failure() {
    assert_eq!(exit_error_message(Some(0), "ignored"), None);
    let cost = exit_error_message(Some(3), "").expect("cost cap message");
    assert!(
        cost.contains("cost limit") && cost.contains("exit 3"),
        "{cost}"
    );
    let credential =
        exit_error_message(Some(1), "401: invalid API key").expect("credential message");
    assert!(credential.contains("credential"), "{credential}");
    let plain = exit_error_message(Some(2), "final boom").expect("plain message");
    assert!(
        plain.contains("code 2") && plain.contains("final boom"),
        "{plain}"
    );
    let killed = exit_error_message(None, "").expect("signal message");
    assert!(killed.contains("terminated unexpectedly"), "{killed}");
}
