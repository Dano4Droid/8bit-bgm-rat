//! The real headless omp runner: binary resolution, a worker-thread
//! `--version` probe, one stateless `omp -p --mode json --no-session
//! --approval-mode yolo` spawn per message with stdin null, hidden
//! no-console Windows behaviour, piped stdout/stderr, an NDJSON line
//! reader feeding mapped [`ChatEvent`]s, and stop/drop cleanup that
//! kills and reaps the child and removes the per-run addendum file.
//!
//! Resolution order: explicit `BGMRAT_OMP_BIN` override, then
//! `%LOCALAPPDATA%\omp\omp.exe`, then a directly spawnable `omp.exe`
//! on PATH. `.cmd`/`.bat` shims are rejected naming the override.
//! The probe runs off the UI thread with a timeout and warns below
//! version 19.4.1; availability is cached and polled by the tab.
//! Submodules: `resolve` (binary + probe), `threads` (waiter/reader/
//! stderr plumbing and exit mapping).

mod resolve;
mod threads;

use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{SystemTime, UNIX_EPOCH};

use super::runner::{ChatEvent, ChatRequest, ChatRunner, RunnerAvailability};
use resolve::{
    ENV_OMP_BIN, format_version, hidden_command, parse_omp_version, probe_binary,
    resolve_omp_binary, version_is_outdated,
};
use threads::{StderrTail, run_stderr_reader, run_stdout_reader, run_waiter};

static ADDENDUM_COUNTER: AtomicU64 = AtomicU64::new(0);

/// The final spawn argv: the resolved executable, the base flags with
/// `--append-system-prompt <addendum>` inserted, and the prompt last.
pub(crate) fn spawn_argv(exe: &Path, base_argv: &[String], addendum_path: &Path) -> Vec<String> {
    let mut argv = vec![exe.display().to_string()];
    // The caller always passes `runner_argv` output (flags + prompt);
    // a shorter base argv still gets the flag inserted before its
    // positional prompt rather than inventing flags here.
    if base_argv.len() >= 2 {
        argv.extend(base_argv[1..base_argv.len() - 1].iter().cloned());
    }
    argv.push("--append-system-prompt".to_owned());
    argv.push(addendum_path.display().to_string());
    if let Some(prompt) = base_argv.last() {
        argv.push(prompt.clone());
    }
    argv
}

/// Write the per-run addendum to a unique temp file.
fn write_addendum(content: &str) -> Result<PathBuf, String> {
    let sequence = ADDENDUM_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "bgmrat-omp-addendum-{}-{sequence}-{nanos}.md",
        std::process::id()
    ));
    std::fs::write(&path, content)
        .map_err(|error| format!("could not write chat addendum {}: {error}", path.display()))?;
    Ok(path)
}

/// One in-flight child and its plumbing threads.
struct ActiveRun {
    kill_tx: mpsc::Sender<()>,
    waiter: Option<std::thread::JoinHandle<()>>,
    reader: Option<std::thread::JoinHandle<()>>,
    stderr_thread: Option<std::thread::JoinHandle<()>>,
    receiver: mpsc::Receiver<ChatEvent>,
    addendum_path: PathBuf,
}

/// The production runner: resolves and probes the omp binary off the
/// UI thread, spawns it hidden per message, and owns child/thread/
/// addendum cleanup (also via `Drop`, for quit and panic).
pub struct OmpRunner {
    forced: Option<PathBuf>,
    env_override: Option<OsString>,
    availability: RunnerAvailability,
    probe_rx: Option<mpsc::Receiver<Result<String, String>>>,
    run: Option<ActiveRun>,
}

impl OmpRunner {
    /// A runner resolving the binary from the environment at use time
    /// (`BGMRAT_OMP_BIN` captured now, localappdata/PATH read live).
    pub fn new() -> Self {
        Self {
            forced: None,
            env_override: std::env::var_os(ENV_OMP_BIN).filter(|v| !v.is_empty()),
            availability: RunnerAvailability::Unknown,
            probe_rx: None,
            run: None,
        }
    }

    /// A runner pinned to `exe` (fake-binary tests and the live test);
    /// environment resolution is bypassed, shim paths still rejected.
    /// Test/live seam only — production always uses [`Self::new`].
    #[cfg(test)]
    pub fn with_executable(exe: impl Into<PathBuf>) -> Self {
        let mut runner = Self::new();
        runner.forced = Some(exe.into());
        runner.env_override = None;
        runner
    }

    fn resolve(&self) -> Result<PathBuf, String> {
        resolve_omp_binary(
            self.forced.as_deref(),
            self.env_override.as_ref(),
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .as_deref(),
            std::env::var_os("PATH").as_ref(),
        )
    }

    /// Signal, join and drop the in-flight run (if any), removing its
    /// addendum file. With `signal_kill` the child is killed first;
    /// without it the run is already over and this only reaps threads.
    fn terminate_run(&mut self, signal_kill: bool) {
        let Some(mut run) = self.run.take() else {
            return;
        };
        if signal_kill {
            let _ = run.kill_tx.send(());
        }
        if let Some(waiter) = run.waiter.take() {
            let _ = waiter.join();
        }
        if let Some(reader) = run.reader.take() {
            let _ = reader.join();
        }
        if let Some(stderr_thread) = run.stderr_thread.take() {
            let _ = stderr_thread.join();
        }
        let _ = std::fs::remove_file(&run.addendum_path);
    }
}

impl Default for OmpRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl ChatRunner for OmpRunner {
    fn start(&mut self, request: &ChatRequest) -> Result<(), String> {
        if self.run.is_some() {
            return Err("A chat run is already in progress.".to_owned());
        }
        let exe = self.resolve().inspect_err(|message| {
            self.availability = RunnerAvailability::Unavailable {
                message: message.clone(),
            };
        })?;
        let addendum_path = write_addendum(&request.addendum)?;
        let argv = spawn_argv(&exe, &request.argv, &addendum_path);
        let mut command = hidden_command(&exe);
        command
            .args(&argv[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .current_dir(&request.cwd)
            .envs(request.env.iter().map(|(k, v)| (k, v)));
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                let _ = std::fs::remove_file(&addendum_path);
                return Err(format!("Could not start omp ({}): {error}", exe.display()));
            }
        };
        let (event_tx, event_rx) = mpsc::channel::<ChatEvent>();
        let (kill_tx, kill_rx) = mpsc::channel::<()>();
        let exit_code: Arc<Mutex<Option<Option<i32>>>> = Arc::new(Mutex::new(None));
        let tail = Arc::new(Mutex::new(StderrTail {
            lines: VecDeque::new(),
            done: false,
        }));

        let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&addendum_path);
            return Err("Could not start omp: missing child pipes".to_owned());
        };
        // Hand the child to the waiter thread over a channel so a
        // waiter-spawn failure still leaves it owned here to kill
        // and reap, instead of dropping it live with the closure.
        let (child_tx, child_rx) = mpsc::channel::<Child>();
        let waiter = {
            let exit_code = Arc::clone(&exit_code);
            match std::thread::Builder::new()
                .name("bgmrat-omp-waiter".into())
                .spawn(move || {
                    if let Ok(mut child) = child_rx.recv() {
                        run_waiter(&mut child, &kill_rx, &exit_code);
                    }
                }) {
                Ok(handle) => handle,
                Err(error) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = std::fs::remove_file(&addendum_path);
                    return Err(format!("could not start omp monitor: {error}"));
                }
            }
        };
        if let Err(send_error) = child_tx.send(child) {
            let mut child = send_error.0;
            let _ = child.kill();
            let _ = child.wait();
            let _ = waiter.join();
            let _ = std::fs::remove_file(&addendum_path);
            return Err("could not start omp monitor: child handover failed".to_owned());
        }
        let stderr_thread = {
            let tail = Arc::clone(&tail);
            match std::thread::Builder::new()
                .name("bgmrat-omp-stderr".into())
                .spawn(move || run_stderr_reader(stderr, &tail))
            {
                Ok(handle) => handle,
                Err(error) => {
                    let _ = kill_tx.send(());
                    let _ = waiter.join();
                    let _ = std::fs::remove_file(&addendum_path);
                    return Err(format!("could not start omp monitor: {error}"));
                }
            }
        };
        let reader = {
            let exit_code = Arc::clone(&exit_code);
            match std::thread::Builder::new()
                .name("bgmrat-omp-reader".into())
                .spawn(move || run_stdout_reader(stdout, exit_code, tail, event_tx))
            {
                Ok(handle) => handle,
                Err(error) => {
                    let _ = kill_tx.send(());
                    let _ = waiter.join();
                    let _ = stderr_thread.join();
                    let _ = std::fs::remove_file(&addendum_path);
                    return Err(format!("could not start omp monitor: {error}"));
                }
            }
        };
        self.run = Some(ActiveRun {
            kill_tx,
            waiter: Some(waiter),
            reader: Some(reader),
            stderr_thread: Some(stderr_thread),
            receiver: event_rx,
            addendum_path,
        });
        Ok(())
    }

    fn stop(&mut self) {
        self.terminate_run(true);
    }

    fn poll_events(&mut self) -> Vec<ChatEvent> {
        let Some(run) = self.run.as_mut() else {
            return Vec::new();
        };
        let mut events = Vec::new();
        while let Ok(event) = run.receiver.try_recv() {
            events.push(event);
        }
        let reader_finished = run
            .reader
            .as_ref()
            .map(|handle| handle.is_finished())
            .unwrap_or(true);
        if reader_finished {
            // Always signal kill: the reader can also finish via its
            // bounded exit-code wait while the child still runs, and
            // joining its waiter without a kill would block forever.
            // Signalling an already-exited waiter is a no-op.
            self.terminate_run(true);
        }
        events
    }

    fn begin_probe(&mut self) {
        if self.probe_rx.is_some() {
            return;
        }
        // Re-probe on every activation: a transient timeout or an omp
        // installed while the app runs must not stick for the whole
        // launch behind a cached verdict.
        self.availability = RunnerAvailability::Unknown;
        let forced = self.forced.clone();
        let env_override = self.env_override.clone();
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("bgmrat-omp-probe".into())
            .spawn(move || {
                let local_appdata = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
                let outcome = resolve_omp_binary(
                    forced.as_deref(),
                    env_override.as_ref(),
                    local_appdata.as_deref(),
                    std::env::var_os("PATH").as_ref(),
                )
                .and_then(|exe| probe_binary(&exe));
                let _ = tx.send(outcome);
            });
        match spawned {
            Ok(_) => {
                self.probe_rx = Some(rx);
                self.availability = RunnerAvailability::Probing;
            }
            Err(_) => {
                self.availability = RunnerAvailability::Unavailable {
                    message: "could not start the omp version probe".to_owned(),
                };
            }
        }
    }

    fn poll_availability(&mut self) -> RunnerAvailability {
        match &self.availability {
            RunnerAvailability::Available { .. } | RunnerAvailability::Unavailable { .. } => {
                return self.availability.clone();
            }
            _ => {}
        }
        if self.probe_rx.is_none() {
            return RunnerAvailability::Unknown;
        }
        let outcome = {
            let Some(rx) = &self.probe_rx else {
                return self.availability.clone();
            };
            rx.try_recv()
        };
        match outcome {
            Ok(Ok(version_text)) => {
                let parsed = parse_omp_version(&version_text);
                self.availability = RunnerAvailability::Available {
                    version: parsed.map(format_version).unwrap_or(version_text),
                    outdated: parsed.is_some_and(version_is_outdated),
                };
                self.probe_rx = None;
            }
            Ok(Err(message)) => {
                self.availability = RunnerAvailability::Unavailable { message };
                self.probe_rx = None;
            }
            Err(mpsc::TryRecvError::Empty) => {
                self.availability = RunnerAvailability::Probing;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.availability = RunnerAvailability::Unavailable {
                    message: "omp version probe failed".to_owned(),
                };
                self.probe_rx = None;
            }
        }
        self.availability.clone()
    }
}

impl Drop for OmpRunner {
    fn drop(&mut self) {
        self.terminate_run(true);
    }
}

#[cfg(test)]
#[path = "omp/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "omp/tests_spawn.rs"]
mod tests_spawn;

#[cfg(test)]
#[path = "omp/tests_live.rs"]
mod tests_live;
