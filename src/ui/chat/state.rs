//! Chat tab state: transcript, in-memory history, live run buffers, focus
//! and scroll.
//!
//! History is the in-memory copy of the bound song's sidecar (see
//! [`super::sidecar`]): prompt, operation and reply entries with
//! ISO-8601 UTC timestamps, persisted on every append. Live
//! text/thinking/tool activity never enters history; only completed
//! prompts, operation summaries and replies do.

use std::time::Instant;

use super::runner::RunnerAvailability;
use super::session::SessionState;
use crate::ui::widgets::TextField;

/// The longest prompt the tab sends, in characters (Windows argv limit).
pub const MAX_PROMPT_CHARS: usize = 4000;

/// Which surface of the Chat tab currently owns the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatFocus {
    /// No Chat surface owns printable keys: shell `?` and `[`/`]` stay live.
    Neutral,
    /// Printable keys type into the single-line input.
    Input,
    /// Printable/editing keys edit the header session id box.
    SessionId,
    /// Keys keep their normal shell meaning; scrolling stays here.
    Transcript,
}

impl ChatFocus {
    /// The next surface in the Tab cycle: Neutral → Input → Session id →
    /// Transcript → Neutral.
    pub fn next(self) -> Self {
        match self {
            Self::Neutral => Self::Input,
            Self::Input => Self::SessionId,
            Self::SessionId => Self::Transcript,
            Self::Transcript => Self::Neutral,
        }
    }

    /// Reverse along the ring: Neutral → Transcript → Session id → Input →
    /// Neutral.
    pub fn previous(self) -> Self {
        match self {
            Self::Neutral => Self::Transcript,
            Self::Input => Self::Neutral,
            Self::SessionId => Self::Input,
            Self::Transcript => Self::SessionId,
        }
    }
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

/// The kind of one history entry; mirrors the sidecar entry kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryKind {
    Prompt,
    Operation,
    Reply,
}

impl HistoryKind {
    /// The sidecar `kind` string for this entry kind.
    pub fn name(self) -> &'static str {
        match self {
            Self::Prompt => "prompt",
            Self::Operation => "operation",
            Self::Reply => "reply",
        }
    }

    /// The transcript line kind a restored or recorded entry renders as.
    pub fn line_kind(self) -> LineKind {
        match self {
            Self::Prompt => LineKind::Prompt,
            Self::Operation => LineKind::Operation,
            Self::Reply => LineKind::Assistant,
        }
    }
}

/// One in-memory history entry, appended at send, per operation summary
/// and per completed assistant reply. `timestamp` is the ISO-8601 UTC
/// string the sidecar persists verbatim across save/load cycles.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryEntry {
    pub kind: HistoryKind,
    pub text: String,
    pub timestamp: String,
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
    /// Prompt/operation/reply history for the bound song; the sidecar
    /// file holds exactly this vector (see [`super::sidecar`]).
    pub history: Vec<HistoryEntry>,
    /// Why the bound song's sidecar is malformed, when it is: sending is
    /// blocked and the file preserved until Clear chat resets it.
    pub sidecar_error: Option<String>,
    /// The bound conversation's omp session state (id + disabled flag),
    /// restored from its sidecar on binding and held in memory until the
    /// first history save when no sidecar exists yet.
    pub session: SessionState,
    /// The session id box's draft text. Edits here are drafts only:
    /// they reach `session` (and the sidecar) solely through a
    /// successful send's commit, and reset to `session.id` whenever
    /// the box is (re)bound to a conversation.
    pub session_id_input: TextField,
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
    /// Agent binary availability from the runner's version probe,
    /// shown in the tab header/warnings.
    pub availability: RunnerAvailability,
    /// Whether `<workspace>/.omp/skills/bgmrat-api/SKILL.md` was
    /// missing at the last activation/send check; the tab warns and
    /// sending is refused while it is.
    pub skill_missing: bool,
}

impl Default for ChatState {
    fn default() -> Self {
        Self::new()
    }
}

impl ChatState {
    pub fn new() -> Self {
        let session = SessionState::fresh();
        let session_id_input = TextField::new(&session.id);
        Self {
            focus: ChatFocus::Neutral,
            input: TextField::new(""),
            entries: Vec::new(),
            history: Vec::new(),
            sidecar_error: None,
            session,
            session_id_input,
            live_text: String::new(),
            live_thinking: String::new(),
            run: RunState::Idle,
            usage: UsageTotals::default(),
            turns: 0,
            scroll_offset: 0,
            transcript_height: 10,
            bound_filename: None,
            api_error_reported: false,
            availability: RunnerAvailability::Unknown,
            skill_missing: false,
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
            timestamp: super::timestamp::now_timestamp(),
        });
    }

    /// Start a fresh conversation in memory: the restored sidecar entries
    /// (or none, for a missing sidecar) become both the history and the
    /// visible transcript, oldest first.
    pub fn replace_conversation(&mut self, entries: Vec<HistoryEntry>) {
        self.entries.clear();
        self.clear_live();
        self.scroll_offset = 0;
        for entry in &entries {
            self.entries.push(TranscriptEntry {
                kind: entry.kind.line_kind(),
                text: entry.text.clone(),
                at: Instant::now(),
            });
        }
        self.history = entries;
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

    /// Bind a conversation's committed session state, resetting the
    /// box draft to the committed id (any previous draft discarded).
    pub fn bind_session(&mut self, session: SessionState) {
        self.session_id_input = TextField::new(&session.id);
        self.session = session;
    }

    /// Commit a validated session id after a successful send start:
    /// the id becomes the committed state and the box text is replaced
    /// with it, normalized.
    pub fn commit_session_id(&mut self, id: String) {
        self.session.id = id;
        self.session_id_input = TextField::new(&self.session.id);
    }

    /// Clear chat: transcript and history reset, follow-tail restored,
    /// any malformed-sidecar block lifted, and the session state reset
    /// to enabled with a fresh id (the fresh state persists only when
    /// the next history save writes a new sidecar). The input text
    /// survives. File removal is the caller's job (see
    /// `super::history::clear`).
    pub fn clear_chat(&mut self) {
        self.entries.clear();
        self.history.clear();
        self.sidecar_error = None;
        self.bind_session(SessionState::fresh());
        self.clear_live();
        self.scroll_offset = 0;
    }
}
