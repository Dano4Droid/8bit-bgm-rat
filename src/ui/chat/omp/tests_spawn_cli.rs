//! Run-directory lifecycle through the fake-omp spawn harness:
//! the materialized CLI lives for a hanging run, stop and drop both
//! remove the whole directory, and a spawn failure that happens
//! after the directory is created still cleans it up. Shared fake
//! harness helpers live in `tests_spawn`.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::OmpRunner;
use super::run_directory::RUN_COUNTER;
use super::tests_spawn::{
    assert_cli_materialized, assert_pid_dead, fake_omp, pid_alive, test_request, wait_for_file,
    wait_until_gone,
};
use crate::ui::chat::runner::ChatRunner;

/// The sequence a `bgmrat-omp-run-<pid>-<sequence>-<nanos>` name
/// carries, if it is one of this process's run directories.
fn run_sequence(path: &Path) -> Option<u64> {
    let name = path.file_name()?.to_str()?;
    let rest = name.strip_prefix(&format!("bgmrat-omp-run-{}-", std::process::id()))?;
    rest.split('-').next()?.parse().ok()
}

/// This process's run directories created at or after `sequence`.
fn directories_since(sequence: u64) -> Vec<PathBuf> {
    std::fs::read_dir(std::env::temp_dir())
        .expect("temp dir readable")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| run_sequence(path).is_some_and(|seq| seq >= sequence))
        .collect()
}

#[test]
fn stop_kills_and_reaps_a_hanging_run() {
    let dir = TempDir::new().expect("tempdir");
    let mut runner = OmpRunner::with_executable(fake_omp());
    runner
        .start(&test_request(dir.path(), Some("hang")))
        .expect("fake run starts");
    let pid: u32 = wait_for_file(&dir.path().join("pid.txt"))
        .trim()
        .parse()
        .expect("pid file");
    assert!(pid_alive(pid), "fake run is hanging");
    // In hang mode the fake has already copied the CLI out and
    // dumped its env before hanging.
    let info = wait_for_file(&dir.path().join("info.txt"));
    let run_directory = assert_cli_materialized(dir.path(), &info);
    assert!(run_directory.exists(), "run directory lives during the run");
    runner.stop();
    assert_pid_dead(pid);
    assert!(runner.poll_events().is_empty(), "no events after stop");
    wait_until_gone(&mut runner, &run_directory);
}

#[test]
fn drop_kills_and_reaps_a_hanging_run() {
    let dir = TempDir::new().expect("tempdir");
    let pid = {
        let mut runner = OmpRunner::with_executable(fake_omp());
        runner
            .start(&test_request(dir.path(), Some("hang")))
            .expect("fake run starts");
        wait_for_file(&dir.path().join("pid.txt"))
            .trim()
            .parse()
            .expect("pid file")
    };
    assert_pid_dead(pid);
}

#[test]
fn drop_removes_the_run_directory() {
    let dir = TempDir::new().expect("tempdir");
    let run_directory = {
        let mut runner = OmpRunner::with_executable(fake_omp());
        runner
            .start(&test_request(dir.path(), Some("hang")))
            .expect("fake run starts");
        let info = wait_for_file(&dir.path().join("info.txt"));
        assert_cli_materialized(dir.path(), &info)
    };
    assert!(
        !run_directory.exists(),
        "run directory leaked on drop: {}",
        run_directory.display()
    );
}

/// A `.exe` that resolves but cannot spawn fails *after* the run
/// directory is created; the guard must still remove it. The child
/// never runs, so it cannot report the directory it was handed:
/// instead the check is scoped by the run counter - no directory
/// created by this process at/after the pre-start sequence may
/// remain. Parallel tests' directories (also >= the sequence) end
/// with their runs, so the bounded wait is for those to finish; a
/// leaked directory of our own would block it forever.
#[test]
fn spawn_failure_after_creation_cleans_the_run_directory() {
    let dir = TempDir::new().expect("tempdir");
    let bogus = dir.path().join("bogus-omp.exe");
    std::fs::write(&bogus, b"not an executable").expect("bogus exe");
    let sequence_before = RUN_COUNTER.load(Ordering::Relaxed);
    let mut runner = OmpRunner::with_executable(&bogus);
    let error = runner
        .start(&test_request(dir.path(), None))
        .expect_err("bogus exe must fail to spawn");
    assert!(error.contains("Could not start omp"), "{error}");
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let remaining = directories_since(sequence_before);
        if remaining.is_empty() {
            return;
        }
        let _ = runner.poll_events();
        assert!(
            Instant::now() < deadline,
            "run directory leaked after spawn failure: {remaining:?}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}
