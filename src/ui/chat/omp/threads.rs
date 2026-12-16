//! The runner's plumbing threads: the child waiter (kill signal ->
//! exit code), the stderr tail collector, and the NDJSON stdout
//! reader that maps lines to events as they arrive and closes the
//! run with the held terminal frame or the mapped failure.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStderr, ChildStdout};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use super::super::mapper::OmpMapper;
use super::super::runner::ChatEvent;

/// Stderr lines retained for the failure tail shown in the tab.
const STDERR_TAIL_LINES: usize = 20;
/// Characters of stderr tail attached to a failure message.
const STDERR_TAIL_CHARS: usize = 2000;

/// Shared stderr tail: the last lines, plus completion so the reader
/// thread knows when the snapshot is stable.
pub(super) struct StderrTail {
    pub(super) lines: VecDeque<String>,
    pub(super) done: bool,
}

impl StderrTail {
    fn text(&self) -> String {
        let joined = self.lines.iter().cloned().collect::<Vec<_>>().join("\n");
        if joined.chars().count() <= STDERR_TAIL_CHARS {
            return joined;
        }
        joined
            .chars()
            .skip(joined.chars().count() - STDERR_TAIL_CHARS)
            .collect()
    }
}

/// Whether a stderr tail reads like a credential/authentication
/// failure (provider login, API key), deserving its own hint.
pub(super) fn credential_shaped(text: &str) -> bool {
    let lower = text.to_lowercase();
    [
        "credential",
        "api key",
        "apikey",
        "api_key",
        "unauthorized",
        "invalid token",
        "authentication failed",
        "not logged in",
        "no credentials",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

/// Map a child exit to the error shown in the tab; `None` is success
/// (exit 0). Exit 3 is omp's cost cap; credential-shaped stderr gets
/// its hint on any other failure.
pub(super) fn exit_error_message(code: Option<i32>, stderr_tail: &str) -> Option<String> {
    let tail = stderr_tail.trim();
    let with_tail = |message: String| {
        if tail.is_empty() {
            message
        } else {
            format!("{message}\n{tail}")
        }
    };
    match code {
        Some(0) => None,
        Some(3) => Some(with_tail(
            "omp stopped because the cost limit was reached (exit 3). \
             Raise the limit in your omp configuration or start a new chat."
                .to_owned(),
        )),
        Some(status) if credential_shaped(tail) => Some(with_tail(format!(
            "omp failed with a credential error (exit {status}). \
             Check your omp/provider login and API keys, then try again."
        ))),
        Some(status) => Some(with_tail(format!("omp exited with code {status}."))),
        None if credential_shaped(tail) => Some(with_tail(
            "omp failed with a credential error. \
             Check your omp/provider login and API keys, then try again."
                .to_owned(),
        )),
        None => Some(with_tail("omp terminated unexpectedly.".to_owned())),
    }
}

/// Waiter loop: poll the child, kill it on signal, and publish the
/// exit code for the reader thread's final-event decision.
pub(super) fn run_waiter(
    child: &mut Child,
    kill_rx: &mpsc::Receiver<()>,
    exit_code: &Arc<Mutex<Option<Option<i32>>>>,
) {
    let code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code(),
            Ok(None) => {
                if kill_rx.try_recv().is_ok() {
                    let _ = child.kill();
                    break child.wait().ok().and_then(|status| status.code());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(_) => break None,
        }
    };
    // Recover from poisoning rather than dropping the publication:
    // the reader's final-event decision depends on this slot.
    let mut slot = exit_code.lock().unwrap_or_else(|e| e.into_inner());
    *slot = Some(code);
}

/// Stderr collector: retain only the tail lines, then mark completion.
pub(super) fn run_stderr_reader(stderr: ChildStderr, tail: &Arc<Mutex<StderrTail>>) {
    let mut reader = BufReader::new(stderr);
    let mut buffer: Vec<u8> = Vec::new();
    loop {
        buffer.clear();
        match reader.read_until(b'\n', &mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let line = String::from_utf8_lossy(&buffer).trim_end().to_owned();
                let mut tail = tail.lock().unwrap_or_else(|e| e.into_inner());
                tail.lines.push_back(line);
                while tail.lines.len() > STDERR_TAIL_LINES {
                    tail.lines.pop_front();
                }
            }
        }
    }
    tail.lock().unwrap_or_else(|e| e.into_inner()).done = true;
}

/// Stdout reader: map NDJSON lines to events as they arrive (holding
/// the terminal `AgentEnd` until the exit code is known), then close
/// the run with `AgentEnd` on clean exit or the mapped error.
pub(super) fn run_stdout_reader(
    stdout: ChildStdout,
    exit_code: Arc<Mutex<Option<Option<i32>>>>,
    tail: Arc<Mutex<StderrTail>>,
    event_tx: mpsc::Sender<ChatEvent>,
) {
    let mut reader = BufReader::new(stdout);
    let mut mapper = OmpMapper::new();
    let mut buffer: Vec<u8> = Vec::new();
    let mut receiver_gone = false;
    loop {
        buffer.clear();
        match reader.read_until(b'\n', &mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let line = String::from_utf8_lossy(&buffer);
                for event in mapper.feed_line(&line) {
                    if matches!(event, ChatEvent::AgentEnd) {
                        continue;
                    }
                    if event_tx.send(event).is_err() {
                        receiver_gone = true;
                        break;
                    }
                }
                if receiver_gone {
                    break;
                }
            }
        }
    }
    if receiver_gone {
        return;
    }
    // Wait for the waiter to publish the exit code, then for the
    // stderr tail to settle (both bounded so a wedged helper thread
    // can never hang Stop forever).
    let code_deadline = Instant::now() + Duration::from_secs(600);
    let code = loop {
        let slot = exit_code.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(code) = *slot {
            break code;
        }
        if Instant::now() >= code_deadline {
            break None;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let tail_deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let settled = tail.lock().unwrap_or_else(|e| e.into_inner()).done;
        if settled || Instant::now() >= tail_deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let tail_text = tail.lock().unwrap_or_else(|e| e.into_inner()).text();
    // Exit 0 closes the run even if the terminal frame was never seen
    // (an unknown-but-clean omp shape must not hang the tab forever);
    // any failure reports its mapped error instead of the held AgentEnd.
    match exit_error_message(code, &tail_text) {
        None => {
            let _ = event_tx.send(ChatEvent::AgentEnd);
        }
        Some(message) => {
            let _ = event_tx.send(ChatEvent::Error(message));
        }
    }
}
