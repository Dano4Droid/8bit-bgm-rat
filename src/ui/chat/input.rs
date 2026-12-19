//! Chat run operations and keys: sending through the runner seam, live
//! event application, Stop/interrupted, scrolling, lazy API start on
//! activation, and song-binding sync.
//!
//! Focus precedence (spec): activation enters Neutral, where `?` and
//! bare `[`/`]` keep their shell meanings, Enter is inert, printable
//! keys are ignored, Esc stops a run, and Page keys scroll; Tab enters
//! the input (Shift+Tab/BackTab cycles backward). With the input
//! focused, printable keys — `?`, `[`, `]` included — type; Enter sends;
//! Esc stops a run or moves focus (text kept); Page keys scroll. With
//! the session box focused, the same text-field keys edit the draft id,
//! Enter is ignored, Esc stops a run staying in the box or returns to
//! the input when idle, and Tab cycles on to the transcript. With the
//! transcript focused, `?`/`[`/`]` and Ctrl shortcuts keep their shell
//! meanings and Tab returns to Neutral. Ctrl+Shift+X clears from any
//! focus but is ignored while running (see [`super::history`]).
//! Prompts, operation summaries and replies are recorded through
//! `super::history` so they also reach the sidecar; a malformed sidecar
//! blocks sending until Clear chat resets it.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::addendum::{AddendumFacts, build_addendum};
use super::history::{record as record_history, sync_binding};
use super::runner::{ChatEvent, ChatRequest, runner_argv};
use super::state::{ChatFocus, HistoryKind, LineKind, MAX_PROMPT_CHARS, RunState};
use crate::ui::App;
use crate::ui::api::{ENV_API_CLI, operation_reference};
use crate::ui::widgets::{TextField, TextFieldOutcome};

impl App {
    /// Drain queued runner events onto this thread — called every UI loop
    /// iteration and from `tick`, so a stream is never starved by input.
    /// Also syncs the song binding: a filename change stops any run.
    pub(crate) fn drain_chat_events(&mut self) {
        sync_binding(self);
        poll_availability(self);
        let events = self.chat_runner.poll_events();
        for event in events {
            apply_event(self, event);
        }
    }
}

/// Whether the Chat tab is enabled: the active song has a saved file.
/// Dirty-but-saved stays enabled; only the binding matters.
pub(crate) fn is_enabled(app: &App) -> bool {
    app.filename.is_some()
}

/// Chat activation: enter Neutral focus (never auto-focus the input) and
/// lazily start the localhost API. A start failure surfaces as an error
/// line in the tab.
pub(crate) fn activate(app: &mut App) {
    sync_binding(app);
    app.chat.focus = ChatFocus::Neutral;
    refresh_skill(app);
    app.chat_runner.begin_probe();
    poll_availability(app);
    let _ = ensure_api(app);
}

fn refresh_skill(app: &mut App) {
    app.chat.skill_missing = !super::skill::skill_installed(&app.dir);
}

fn poll_availability(app: &mut App) {
    app.chat.availability = app.chat_runner.poll_availability();
}

/// Start the API if needed; true when an endpoint is live. A failure is
/// reported in the tab once — later attempts retry quietly — and the
/// caller (send) refuses to run an agent with no API behind it.
fn ensure_api(app: &mut App) -> bool {
    if app.api_endpoint().is_some() {
        app.chat.api_error_reported = false;
        return true;
    }
    match app.start_api() {
        Ok(_) => {
            app.chat.api_error_reported = false;
            true
        }
        Err(error) => {
            if !app.chat.api_error_reported {
                app.chat.api_error_reported = true;
                app.chat.push_entry(
                    LineKind::Error,
                    format!("Chat API failed to start: {error}"),
                );
            }
            false
        }
    }
}

/// Move keyboard focus between the input, the session box and the
/// transcript (clicks).
pub(crate) fn set_focus(app: &mut App, focus: ChatFocus) {
    app.chat.focus = focus;
}

/// Handle one Chat-page key; true when the key was consumed here and the
/// shell's normal `?`/`[`/`]` handling must not also see it.
pub(crate) fn key(app: &mut App, key: KeyEvent) -> bool {
    if key.code == KeyCode::BackTab
        || (key.code == KeyCode::Tab && key.modifiers.contains(KeyModifiers::SHIFT))
    {
        app.chat.focus = app.chat.focus.previous();
        return true;
    }
    if key.code == KeyCode::Tab {
        app.chat.focus = app.chat.focus.next();
        return true;
    }
    match app.chat.focus {
        ChatFocus::Neutral => neutral_key(app, key),
        ChatFocus::Input => input_key(app, key),
        ChatFocus::SessionId => super::session_box::session_key(app, key),
        ChatFocus::Transcript => transcript_key(app, key),
    }
}

/// Neutral keeps shell keys (`?`, bare `[`/`]`) and declines everything
/// else; only run-stop and scrolling are Chat-local here.
fn neutral_key(app: &mut App, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Esc if app.chat.run.is_running() => {
            stop_run(app, "Run interrupted");
            true
        }
        KeyCode::PageUp => {
            scroll_page(app, true);
            true
        }
        KeyCode::PageDown => {
            scroll_page(app, false);
            true
        }
        _ => false,
    }
}

fn input_key(app: &mut App, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Esc => {
            if app.chat.run.is_running() {
                stop_run(app, "Run interrupted");
            } else {
                app.chat.focus = ChatFocus::Transcript;
            }
            true
        }
        KeyCode::Enter => {
            send(app);
            true
        }
        KeyCode::PageUp => {
            scroll_page(app, true);
            true
        }
        KeyCode::PageDown => {
            scroll_page(app, false);
            true
        }
        // Every other key the field understands — printable characters
        // including `?`, `[`, `]`, plus the editing keys — types here.
        // Ctrl/Alt chords never reach this handler (the shell's global
        // shortcuts already claimed them), so they stay global.
        code => {
            app.chat.input.handle_key(key) != TextFieldOutcome::Ignored
                || matches!(code, KeyCode::Char(_))
        }
    }
}

fn transcript_key(app: &mut App, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Esc if app.chat.run.is_running() => {
            stop_run(app, "Run interrupted");
            true
        }
        KeyCode::PageUp => {
            scroll_page(app, true);
            true
        }
        KeyCode::PageDown => {
            scroll_page(app, false);
            true
        }
        // `?`, `[`, `]`, printable keys and editing keys keep their
        // normal shell behavior from here.
        _ => false,
    }
}

/// Send the input as the next (single) run. Blank is ignored; over-long,
/// disabled and malformed-sidecar sends are refused with a message, and
/// the input text survives every refusal — only a started run clears it.
fn send(app: &mut App) {
    // Blank is ignored before every other refusal, disabled included.
    let prompt = app.chat.input.trimmed();
    if prompt.is_empty() {
        return;
    }
    // Settle any binding change first so the refusals below (and the
    // malformed-sidecar block) judge the currently bound song.
    sync_binding(app);
    if !is_enabled(app) {
        app.chat
            .push_entry(LineKind::Error, "Save the song first to use Chat.");
        return;
    }
    if app.chat.run.is_running() {
        app.chat
            .push_entry(LineKind::Error, "A chat run is already in progress.");
        return;
    }
    if prompt.chars().count() > MAX_PROMPT_CHARS {
        app.chat.push_entry(
            LineKind::Error,
            format!("Prompt is too long (max {MAX_PROMPT_CHARS} characters)."),
        );
        return;
    }
    if app.chat.sidecar_error.is_some() {
        app.chat.push_entry(
            LineKind::Error,
            "Chat history is malformed; Clear chat (Ctrl+Shift+X) to reset it before sending.",
        );
        return;
    }
    refresh_skill(app);
    if app.chat.skill_missing {
        app.chat.push_entry(
            LineKind::Error,
            format!(
                "{} Send refused until the skill is installed.",
                super::skill::skill_missing_message()
            ),
        );
        return;
    }
    // Session draft handling, after every send refusal above and
    // before the API starts (see `super::session_box::send_candidate`).
    // The candidate commits to the session state only once the
    // runner start below succeeds.
    let candidate = match super::session_box::send_candidate(app) {
        Ok(candidate) => candidate,
        Err(()) => return,
    };
    if !ensure_api(app) {
        return;
    }
    let (Some(filename), Some(endpoint)) = (app.filename.clone(), app.api_endpoint().cloned())
    else {
        return;
    };
    let env = endpoint.environment();
    // The endpoint supplies three pairs; the runner injects the
    // fourth (BGMRAT_API_CLI) at spawn, once the run directory
    // exists. The addendum names all four.
    let mut env_names: Vec<&str> = env.iter().map(|(name, _)| *name).collect();
    env_names.push(ENV_API_CLI);
    let session_argv_id = match &candidate {
        Some(id) => Some(id.as_str()),
        None => app.chat.session.argv_id(),
    };
    let request = ChatRequest {
        argv: runner_argv(&prompt, session_argv_id),
        prompt: prompt.clone(),
        cwd: app.dir.clone(),
        env: env
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
        addendum: build_addendum(&AddendumFacts {
            env_names: &env_names,
            operation_reference: &operation_reference(),
            song_path: &app.dir.join(&filename),
            sidecar_path: &super::sidecar::sidecar_path(&app.dir, &filename),
        }),
    };
    match app.chat_runner.start(&request) {
        Ok(()) => {}
        Err(message) => {
            // Nothing commits: the candidate (or the freshly
            // generated id) stays in the box as an uncommitted draft
            // and no history — hence no sidecar — is written.
            if let Some(candidate) = &candidate {
                app.chat.session_id_input = TextField::new(candidate);
            }
            app.chat.push_entry(LineKind::Error, message);
            return;
        }
    }
    if let Some(candidate) = candidate {
        app.chat.commit_session_id(candidate);
    }
    app.chat.input = TextField::new("");
    app.chat.reset_run_counters();
    app.chat.run = RunState::Running {
        started_at: std::time::Instant::now(),
    };
    app.chat.scroll_offset = 0;
    record_history(app, HistoryKind::Prompt, prompt);
}

/// Kill the live run and mark it interrupted in the transcript. Live
/// buffers are dropped uncommitted; queued late events are ignored
/// because the run is no longer running.
pub(crate) fn stop_run(app: &mut App, reason: &str) {
    if !app.chat.run.is_running() {
        return;
    }
    app.chat_runner.stop();
    app.chat.run = RunState::Idle;
    app.chat.clear_live();
    app.chat.push_entry(LineKind::Error, reason.to_owned());
}

/// Apply one mapped runner event to the transcript/history/run state.
/// Anything arriving while idle (e.g. queued before a Stop) is dropped.
fn apply_event(app: &mut App, event: ChatEvent) {
    if !app.chat.run.is_running() {
        return;
    }
    match event {
        ChatEvent::TextDelta(delta) => app.chat.live_text.push_str(&delta),
        ChatEvent::ThinkingDelta(delta) => app.chat.live_thinking.push_str(&delta),
        ChatEvent::MessageEnd { text } => {
            app.chat.turns += 1;
            if !app.chat.live_thinking.trim().is_empty() {
                let thinking = std::mem::take(&mut app.chat.live_thinking);
                app.chat
                    .push_entry(LineKind::Thinking, thinking.trim().to_owned());
            } else {
                app.chat.live_thinking.clear();
            }
            let reply = if text.trim().is_empty() {
                std::mem::take(&mut app.chat.live_text)
            } else {
                app.chat.live_text.clear();
                text
            };
            if !reply.trim().is_empty() {
                record_history(app, HistoryKind::Reply, reply.trim().to_owned());
            }
        }
        ChatEvent::ToolStart { name, detail } => {
            app.chat
                .push_entry(LineKind::Activity, activity_line(&name, &detail, None));
        }
        ChatEvent::ToolEnd {
            name,
            detail,
            is_error,
        } => {
            app.chat.push_entry(
                LineKind::Activity,
                activity_line(&name, &detail, Some(is_error)),
            );
        }
        ChatEvent::Usage(usage) => app.chat.usage.add(usage),
        ChatEvent::AgentEnd => finish_run(app),
        ChatEvent::Error(message) => {
            app.chat.clear_live();
            app.chat.run = RunState::Idle;
            app.chat.push_entry(LineKind::Error, message);
        }
    }
}

fn activity_line(name: &str, detail: &str, is_error: Option<bool>) -> String {
    let mut line = format!("{name} {detail}").trim().to_owned();
    match is_error {
        Some(true) => line.push_str(" (failed)"),
        Some(false) => line.push_str(" (done)"),
        None => {}
    }
    line
}

/// Terminal frame: close the run with its usage/cost summary line.
fn finish_run(app: &mut App) {
    let elapsed = app.chat.run.elapsed_secs();
    let usage = app.chat.usage;
    let turns = app.chat.turns;
    app.chat.run = RunState::Idle;
    app.chat.clear_live();
    app.chat.push_entry(
        LineKind::Usage,
        format!(
            "Usage: {} tokens (in {}, out {}), cost ${:.4}, {elapsed}s, {turns} turns",
            usage.total_tokens, usage.input, usage.output, usage.cost_total
        ),
    );
}

/// Scroll one page toward the head (up) or the tail (down). The offset
/// clamps against the rendered line count on the next draw.
pub(crate) fn scroll_page(app: &mut App, up: bool) {
    let page = app.chat.transcript_height;
    if up {
        app.chat.scroll_offset = app.chat.scroll_offset.saturating_add(page);
    } else {
        app.chat.scroll_offset = app.chat.scroll_offset.saturating_sub(page);
    }
}

/// Scroll by a signed line delta (mouse wheel), toward the head when
/// negative.
pub(crate) fn scroll_by(app: &mut App, delta: i32) {
    if delta < 0 {
        app.chat.scroll_offset = app
            .chat
            .scroll_offset
            .saturating_add(delta.unsigned_abs() as usize);
    } else {
        app.chat.scroll_offset = app.chat.scroll_offset.saturating_sub(delta as usize);
    }
}
