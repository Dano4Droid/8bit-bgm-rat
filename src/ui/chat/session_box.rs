//! The header session id box: its focused keys and the send-time
//! draft candidate derivation.
//!
//! The box edits a draft only (see [`super::state::ChatState`]'s
//! `session_id_input`); [`send_candidate`] is where a draft becomes
//! the id an enabled send runs with — trimmed and ASCII-lowercased,
//! freshly minted when empty, refused when invalid. Committing the
//! candidate to the session state is the sender's job, after the
//! runner start succeeds (see [`super::input`]).

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::input::{is_enabled, scroll_page, stop_run};
use super::session::{generate_id, is_canonical_uuid};
use super::state::{ChatFocus, LineKind};
use crate::ui::App;
use crate::ui::widgets::{TextField, TextFieldOutcome};

/// Whether the session box accepts edits right now: the song is saved,
/// resume is not disabled, and no run is in flight. Focus may still
/// enter the box in the inert states; only the edits are refused.
/// Rendering uses the same predicate for the box's active styling
/// and cursor.
pub(crate) fn session_editable(app: &App) -> bool {
    is_enabled(app) && !app.chat.session.disabled && !app.chat.run.is_running()
}

/// Handle one key while the session box is focused; true when the key
/// was consumed here and the shell must not also see it.
pub(crate) fn session_key(app: &mut App, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Tab => {
            app.chat.focus = app.chat.focus.next();
            true
        }
        KeyCode::Esc => {
            if app.chat.run.is_running() {
                stop_run(app, "Run interrupted");
            } else {
                app.chat.focus = ChatFocus::Input;
            }
            true
        }
        // Enter in the box is ignored: sending requires input focus.
        KeyCode::Enter => true,
        KeyCode::PageUp => {
            scroll_page(app, true);
            true
        }
        KeyCode::PageDown => {
            scroll_page(app, false);
            true
        }
        code => {
            if session_editable(app) {
                // The same single-line field behavior as the prompt
                // input, printable shell keys (`?`, `[`, `]`) included.
                app.chat.session_id_input.handle_key(key) != TextFieldOutcome::Ignored
                    || matches!(code, KeyCode::Char(_))
            } else {
                // Inert (unsaved, disabled, or running): swallow the
                // editing/printable keys so they neither edit the
                // draft nor fall through to their shell meanings.
                matches!(
                    code,
                    KeyCode::Char(_)
                        | KeyCode::Backspace
                        | KeyCode::Delete
                        | KeyCode::Left
                        | KeyCode::Right
                        | KeyCode::Home
                        | KeyCode::End
                )
            }
        }
    }
}

/// Toggle the per-song disabled state (`Ctrl+R`, chat-only).
///
/// Inert while a run is in flight and while the song is unsaved; the
/// shell has already preempted it behind dialogs, song-info and help,
/// and only calls this on the Chat tab with no tracker/generator
/// overlay owning input. A valid non-empty draft is trimmed,
/// ASCII-lowercased and committed, the box replaced with the
/// normalized id; an empty or invalid draft is abandoned and the box
/// restored to the stored id. Re-enabling resumes the same stored id.
/// The toggle persists immediately only when a non-malformed sidecar
/// file exists (see [`super::history::persist_session`]); otherwise
/// it stays memory-only until the next history save.
pub(crate) fn toggle_disabled(app: &mut App) {
    super::history::sync_binding(app);
    if !is_enabled(app) || app.chat.run.is_running() {
        return;
    }
    let normalized = normalized_draft(app);
    if !normalized.is_empty() && is_canonical_uuid(&normalized) {
        app.chat.session.id = normalized;
    }
    app.chat.session.disabled = !app.chat.session.disabled;
    app.chat.session_id_input = TextField::new(&app.chat.session.id);
    super::history::persist_session(app);
}

/// The box draft trimmed and ASCII-lowercased: the one normalization
/// both the `Ctrl+R` commit and the send candidate judge drafts by.
fn normalized_draft(app: &App) -> String {
    app.chat.session_id_input.trimmed().to_ascii_lowercase()
}

/// Derive the session id candidate for one send from the box draft.
///
/// Runs after the existing send refusals and before the API starts.
/// A disabled send ignores the draft entirely (`Ok(None)`). An
/// enabled send trims and ASCII-lowercases the draft: empty mints a
/// fresh v4-layout id, a valid canonical (format-only) id is the
/// candidate, and an invalid non-empty draft pushes the refusal
/// Error line and returns `Err(())` — the caller sends nothing and
/// never falls back to stateless or the stored id.
pub(crate) fn send_candidate(app: &mut App) -> Result<Option<String>, ()> {
    if app.chat.session.disabled {
        return Ok(None);
    }
    let normalized = normalized_draft(app);
    if normalized.is_empty() {
        Ok(Some(generate_id()))
    } else if is_canonical_uuid(&normalized) {
        Ok(Some(normalized))
    } else {
        app.chat.push_entry(
            LineKind::Error,
            "Invalid session id: enter a canonical UUID \
             (8-4-4-4-12 hex) or clear the box for a fresh session.",
        );
        Err(())
    }
}
