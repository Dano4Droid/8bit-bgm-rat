//! Chat tab state: transcript, in-memory history, live run buffers, focus
//! and scroll.
//!
//! History is the in-memory precursor of the ticket 09 sidecar: prompt,
//! operation and reply entries with timestamps, no file behind it yet.
//! Live text/thinking/tool activity never enters history; only completed
//! prompts, operation summaries and replies do.

use std::time::Instant;

use crate::ui::widgets::TextField;

/// The longest prompt the tab sends, in characters (Windows argv limit).
pub const MAX_PROMPT_CHARS: usize = 4000;

/// Which half of the Chat tab currently owns the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatFocus {
    /// Printable keys type into the single-line input.
    Input,
    /// Keys keep their normal shell meaning; scrolling stays here.
    Transcript,
}

/// The kind of one rendered transcript line group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// A user prompt as sent.
    Prompt,
    /// One summarised API mutation during a run.
    Operation,
    /// Completed (or live) assistant text.
    Assistant,
    /// Thinking text, rendered dimmed.
    Thinking,
    /// Tool/API activity; live-state only, never history.
    Activity,
    /// A failure or refusal, shown in the tab.
    Error,
    /// The run's usage/cost summary at completion.
    Usage,
}

/// One committed transcript entry.
#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptEntry {
    pub kind: LineKind,
    pub text: String,
    pub at: Instant,
}

/// The kind of one history entry; mirrors the sidecar schema of ticket 09.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryKind {
    Prompt,
    Operation,
    Reply,
}

/// One in-memory history entry, appended at send, per operation summary
/// and per completed assistant reply.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEntry {
    pub kind: HistoryKind,
    pub text: String,
    pub at: Instant,
}

/// Token/cost totals accumulated from `message_end` usage frames.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UsageTotals {
    pub input: u64,
    pub output: u64,
    pub total_tokens: u64,
    pub cost_total: f64,
}

impl UsageTotals {
    pub fn add(&mut self, other: UsageTotals) {
        self.input += other.input;
        self.output += other.output;
        self.total_tokens += other.total_tokens;
        self.cost_total += other.cost_total;
    }
}

/// Whether an agent run is in flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Idle,
    Running { started_at: Instant },
}

impl RunState {
    pub fn is_running(&self) -> bool {
        matches!(self, Self::Running { .. })
    }

    /// Whole seconds since the run started; zero when idle.
    pub fn elapsed_secs(&self) -> u64 {
        match self {
            Self::Running { started_at } => started_at.elapsed().as_secs(),
            Self::Idle => 0,
        }
    }
}

/// The whole Chat tab's state.
pub struct ChatState {
    pub focus: ChatFocus,
    pub input: TextField,
    /// Committed transcript entries, oldest first.
    pub entries: Vec<TranscriptEntry>,
    /// Prompt/operation/reply history for the bound song (ticket 09
    /// persists this vector to the sidecar).
    pub history: Vec<HistoryEntry>,
    /// In-flight assistant text, cleared at each `message_end`.
    pub live_text: String,
    /// In-flight thinking text, cleared at each `message_end`.
    pub live_thinking: String,
    pub run: RunState,
    /// Usage accumulated by the current (or just-finished) run.
    pub usage: UsageTotals,
    /// Completed assistant messages in the current run.
    pub turns: usize,
    /// Lines scrolled above the tail; zero follows the tail.
    pub scroll_offset: usize,
    /// Transcript viewport height from the latest draw; one page size.
    pub transcript_height: usize,
    /// The saved filename the conversation is bound to; a change stops
    /// any run and rebinds.
    pub bound_filename: Option<String>,
    /// Whether an API start failure was already reported in the tab, so
    /// repeated activations/sends retry quietly instead of spamming.
    pub api_error_reported: bool,
}

impl Default for ChatState {
    fn default() -> Self {
        Self::new()
    }
}

impl ChatState {
    pub fn new() -> Self {
        Self {
            focus: ChatFocus::Input,
            input: TextField::new(""),
            entries: Vec::new(),
            history: Vec::new(),
            live_text: String::new(),
            live_thinking: String::new(),
            run: RunState::Idle,
            usage: UsageTotals::default(),
            turns: 0,
            scroll_offset: 0,
            transcript_height: 10,
            bound_filename: None,
            api_error_reported: false,
        }
    }

    /// Append one committed transcript entry stamped now.
    pub fn push_entry(&mut self, kind: LineKind, text: impl Into<String>) {
        self.entries.push(TranscriptEntry {
            kind,
            text: text.into(),
            at: Instant::now(),
        });
    }

    /// Append one history entry stamped now.
    pub fn push_history(&mut self, kind: HistoryKind, text: impl Into<String>) {
        self.history.push(HistoryEntry {
            kind,
            text: text.into(),
            at: Instant::now(),
        });
    }

    /// Drop the in-flight live buffers without committing them.
    pub fn clear_live(&mut self) {
        self.live_text.clear();
        self.live_thinking.clear();
    }

    /// Reset per-run counters when a new run starts.
    pub fn reset_run_counters(&mut self) {
        self.usage = UsageTotals::default();
        self.turns = 0;
        self.clear_live();
    }

    /// Clear chat: transcript and history reset, follow-tail restored.
    /// The input text survives, and ticket 09's sidecar reset hooks here.
    pub fn clear_chat(&mut self) {
        self.entries.clear();
        self.history.clear();
        self.clear_live();
        self.scroll_offset = 0;
    }
}
