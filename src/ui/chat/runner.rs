//! The injected chat-runner seam: one headless agent run per prompt.
//!
//! The app owns run state and transcript handling; the runner spawns the
//! agent, streams mapped events back over a channel, and dies on `stop`.
//! Ticket 11 supplies the real `omp` implementation; until then the app
//! carries [`UnavailableChatRunner`], and tests inject a scripted fake
//! from `test_support` exactly as they inject recording audio.

use super::state::UsageTotals;

/// One chat message handed to a runner: the trimmed prompt plus the exact
/// argv the real runner would spawn, recorded verbatim by the fake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRequest {
    pub prompt: String,
    pub argv: Vec<String>,
}

/// A mapped agent event (ticket 01 fixture shapes), already translated
/// from NDJSON: text/thinking deltas accumulate live in the transcript
/// until `MessageEnd`, tool activity stays live-only, and `Usage` frames
/// sum into the run totals shown by the terminal `AgentEnd`.
///
/// Variants are constructed by the real runner (ticket 11) and the
/// scripted fake; the lib alone does not build them all yet.
#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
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
    /// One API mutation performed during the run, already summarised.
    OperationSummary(String),
    /// Usage of one assistant message; summed across the run.
    Usage(UsageTotals),
    /// The terminal agent frame: the run is complete.
    AgentEnd,
    /// The run failed (spawn, exit, cost cap, credentials); carrying the
    /// message ends the run.
    Error(String),
}

/// Runs one prompt at a time and streams its events to the UI loop, which
/// drains [`ChatRunner::poll_events`] on every iteration like the API
/// channel — continuous input must never starve the stream.
pub trait ChatRunner {
    /// Start a run for `request`. Err leaves the app idle; the message is
    /// shown in the tab.
    fn start(&mut self, request: &ChatRequest) -> Result<(), String>;

    /// Kill any running agent. The app marks the run interrupted; no
    /// further events from this run may be applied afterwards.
    fn stop(&mut self);

    /// Drain every event queued since the last call, in arrival order.
    fn poll_events(&mut self) -> Vec<ChatEvent>;
}

/// The placeholder runner shipped until ticket 11: sending fails loudly
/// in the tab instead of pretending a run started.
pub struct UnavailableChatRunner;

impl ChatRunner for UnavailableChatRunner {
    fn start(&mut self, _request: &ChatRequest) -> Result<(), String> {
        Err("Chat runner is not available yet".to_owned())
    }

    fn stop(&mut self) {}

    fn poll_events(&mut self) -> Vec<ChatEvent> {
        Vec::new()
    }
}

/// The argv every real run spawns (ticket 11 owns the spawn itself):
/// one stateless headless `omp` per message, the prompt as the single
/// positional argument so normal chat text is never shell-interpreted.
pub fn runner_argv(prompt: &str) -> Vec<String> {
    [
        "omp",
        "-p",
        "--mode",
        "json",
        "--no-session",
        "--approval-mode",
        "yolo",
    ]
    .iter()
    .map(|part| (*part).to_owned())
    .chain(std::iter::once(prompt.to_owned()))
    .collect()
}
