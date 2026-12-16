//! The injected chat-runner seam: one headless agent run per prompt.
//!
//! The app owns run state and transcript handling; the runner spawns the
//! agent, streams mapped events back over a channel, and dies on `stop`.
//! Production is [`super::omp::OmpRunner`]; tests inject a scripted fake
//! from `test_support` exactly as they inject recording audio.

use std::path::PathBuf;

use super::state::UsageTotals;

/// One chat message handed to a runner: the trimmed prompt, the base
/// argv ([`runner_argv`]; the real runner inserts
/// `--append-system-prompt <file>` before the positional prompt), the
/// workspace the child runs in, the environment pairs it receives
/// (the endpoint's three `BGMRAT_API_*` pairs — secrets by env, never
/// argv; the real runner injects a fourth, `BGMRAT_API_CLI`, naming
/// the materialized CLI in its per-run temp directory), and the
/// per-run addendum text the runner writes into that directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRequest {
    pub prompt: String,
    pub argv: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    pub addendum: String,
}

/// A mapped agent event (ticket 01 fixture shapes), already translated
/// from NDJSON: text/thinking deltas accumulate live in the transcript
/// until `MessageEnd`, tool activity stays live-only, and `Usage` frames
/// sum into the run totals shown by the terminal `AgentEnd`. Operation
/// summaries are recorded by the app's API drain (ticket 10), never
/// emitted by a runner.
#[derive(Debug, Clone, PartialEq)]
pub enum ChatEvent {
    /// An assistant text fragment of the in-flight message.
    TextDelta(String),
    /// A thinking fragment of the in-flight message (rendered dimmed).
    ThinkingDelta(String),
    /// The in-flight assistant message ended; `text` is its full text,
    /// empty when only the accumulated deltas carry the reply.
    MessageEnd { text: String },
    /// A tool call started; `detail` is a one-line summary of its input.
    ToolStart { name: String, detail: String },
    /// A tool call finished; `detail` is a one-line summary of its result.
    ToolEnd {
        name: String,
        detail: String,
        is_error: bool,
    },
    /// Usage of one assistant message; summed across the run.
    Usage(UsageTotals),
    /// The terminal agent frame: the run is complete.
    AgentEnd,
    /// The run failed (spawn, exit, cost cap, credentials); carrying the
    /// message ends the run.
    Error(String),
}

/// What the tab shows about the agent binary: still checking, usable
/// (with its version and whether it predates the supported minimum),
/// or why there is no usable binary.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum RunnerAvailability {
    #[default]
    Unknown,
    Probing,
    Available {
        version: String,
        outdated: bool,
    },
    Unavailable {
        message: String,
    },
}

/// Runs one prompt at a time and streams its events to the UI loop, which
/// drains [`ChatRunner::poll_events`] on every iteration like the API
/// channel — continuous input must never starve the stream.
pub trait ChatRunner {
    /// Start a run for `request`. Err leaves the app idle; the message is
    /// shown in the tab.
    fn start(&mut self, request: &ChatRequest) -> Result<(), String>;

    /// Kill any running agent and reap it. The app marks the run
    /// interrupted; no further events from this run may be applied
    /// afterwards.
    fn stop(&mut self);

    /// Drain every event queued since the last call, in arrival order.
    fn poll_events(&mut self) -> Vec<ChatEvent>;

    /// Start the background binary version probe, if this runner has
    /// one. The app calls this on Chat activation only, so merely
    /// drawing other tabs never spawns the agent binary.
    fn begin_probe(&mut self) {}

    /// The current binary-availability snapshot: `Unknown` until a
    /// probe begun with [`ChatRunner::begin_probe`] lands, then
    /// `Probing`, then the cached verdict. The tab polls this every
    /// loop iteration.
    fn poll_availability(&mut self) -> RunnerAvailability {
        RunnerAvailability::Unknown
    }
}

/// The base argv every real run spawns before the addendum flag is
/// inserted: one headless `omp` per message, the prompt as the single
/// positional argument so normal chat text is never shell-interpreted.
/// An enabled session passes `--session-id <uuid>` (omp creates the
/// session on the first run and resumes it after); no session (the
/// disabled state) keeps `--no-session`.
pub fn runner_argv(prompt: &str, session_id: Option<&str>) -> Vec<String> {
    let mut argv: Vec<String> = ["omp", "-p", "--mode", "json"]
        .iter()
        .map(|part| (*part).to_owned())
        .collect();
    match session_id {
        Some(id) => {
            argv.push("--session-id".to_owned());
            argv.push(id.to_owned());
        }
        None => argv.push("--no-session".to_owned()),
    }
    argv.push("--approval-mode".to_owned());
    argv.push("yolo".to_owned());
    argv.push(prompt.to_owned());
    argv
}
