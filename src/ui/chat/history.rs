//! Chat history binding: keeping the in-memory conversation and the
//! bound song's sidecar in step.
//!
//! The conversation is bound to the active saved song. Every binding
//! change — open, new, overwrite-existing Save As, deleting the open
//! song — restores the new song's sidecar (or starts fresh, or surfaces
//! the malformed error and blocks sending). Renaming the open song and
//! a brand-new-target Save As keep the same conversation under the new
//! name (the latter without stopping a run). Prompt, operation-summary
//! and reply appends persist the whole history vector through
//! [`super::sidecar`] as they happen; the app is the only writer.

use super::session::SessionState;
use super::sidecar::{self, LoadOutcome};
use super::state::{HistoryEntry, HistoryKind, LineKind, RunState};
use crate::ui::App;
use crate::ui::dialog::{ConfirmAction, Dialog};

/// Stop a run in flight for a binding change; true when one was stopped.
/// The caller shows the interrupted note once the conversation settles.
fn stop_run_for_rebind(app: &mut App) -> bool {
    if !app.chat.run.is_running() {
        return false;
    }
    app.chat_runner.stop();
    app.chat.run = RunState::Idle;
    app.chat.clear_live();
    true
}

/// Rebind the conversation to the current `App::filename`, restoring its
/// sidecar. A run in flight is stopped first; the interrupted note is
/// then shown above the restored conversation.
pub(crate) fn rebind(app: &mut App) {
    let interrupted = stop_run_for_rebind(app);
    app.chat.bound_filename = app.filename.clone();
    match &app.filename {
        None => {
            app.chat.replace_conversation(Vec::new());
            app.chat.sidecar_error = None;
            app.chat.bind_session(SessionState::fresh());
        }
        Some(name) => match sidecar::load(&app.dir, name) {
            LoadOutcome::Missing => {
                app.chat.replace_conversation(Vec::new());
                app.chat.sidecar_error = None;
                app.chat.bind_session(SessionState::fresh());
            }
            LoadOutcome::Loaded(loaded) => {
                app.chat.replace_conversation(loaded.entries);
                app.chat.sidecar_error = None;
                app.chat.bind_session(loaded.session);
            }
            LoadOutcome::Malformed(message) => {
                app.chat.replace_conversation(Vec::new());
                // A malformed load still shows coherent session state in
                // memory (fresh + enabled) while the file stays preserved.
                app.chat.bind_session(SessionState::fresh());
                app.chat.sidecar_error = Some(message.clone());
                app.chat.push_entry(
                    LineKind::Error,
                    format!(
                        "Chat history sidecar is malformed: {message}. \
                         Clear chat (Ctrl+Shift+X) to reset it."
                    ),
                );
            }
        },
    }
    if interrupted {
        app.chat
            .push_entry(LineKind::Error, "Run interrupted: song changed");
    }
}

/// Rebind keeping the conversation: the bound song was renamed (its
/// sidecar moved with it) or plain-saved under its bound name. When the
/// binding name actually changed, a run in flight stops and the same
/// conversation continues under the new name; an unchanged name (plain
/// save) leaves a run untouched. The session draft is part of the
/// conversation and survives both paths untouched.
pub(crate) fn rebind_keep_conversation(app: &mut App) {
    if app.chat.bound_filename == app.filename {
        return;
    }
    let interrupted = stop_run_for_rebind(app);
    app.chat.bound_filename = app.filename.clone();
    if interrupted {
        app.chat
            .push_entry(LineKind::Error, "Run interrupted: song changed");
    }
}

/// Carry the live conversation onto the current `App::filename` without
/// touching it: a brand-new-target Save As already moved the sidecar
/// there, so only the binding name follows. Unlike
/// [`rebind_keep_conversation`] (rename-open), this never stops a run
/// in flight — saving under a new name is not a song change — and it
/// leaves transcript, history, session state and both drafts in place.
pub(crate) fn carry_binding(app: &mut App) {
    app.chat.bound_filename = app.filename.clone();
}

/// Rebind to the current `App::filename` with a fresh empty conversation,
/// reading no sidecar. Save As uses this when resetting the target's
/// sidecar failed: the target's old history must never be adopted as the
/// new binding's conversation.
pub(crate) fn rebind_fresh(app: &mut App) {
    let interrupted = stop_run_for_rebind(app);
    app.chat.bound_filename = app.filename.clone();
    app.chat.replace_conversation(Vec::new());
    app.chat.sidecar_error = None;
    app.chat.bind_session(SessionState::fresh());
    if interrupted {
        app.chat
            .push_entry(LineKind::Error, "Run interrupted: song changed");
    }
}

/// Safety net for binding changes that bypass the file-operation hooks
/// (direct `App::filename` writes): stop any run and rebind when the
/// filename no longer matches the conversation's binding.
pub(crate) fn sync_binding(app: &mut App) {
    if app.chat.bound_filename != app.filename {
        rebind(app);
    }
}

/// Append one history entry to the transcript and the bound song's
/// sidecar: a sent prompt, an operation summary, or a completed reply.
pub(crate) fn record(app: &mut App, kind: HistoryKind, text: String) {
    app.chat.push_entry(kind.line_kind(), text.clone());
    app.chat.push_history(kind, text);
    persist(app);
}

/// Record one operation summary from the operation layer (the API drain
/// path and the runner-event path share this). Blank summaries are
/// trimmed and dropped: the sidecar loader rejects blank payloads, so
/// recording one would persist a file the next load calls malformed.
pub(crate) fn record_operation_summary(app: &mut App, summary: String) {
    let summary = summary.trim().to_owned();
    if !summary.is_empty() {
        record(app, HistoryKind::Operation, summary);
    }
}

/// Append one operation summary to a named song's sidecar file, starting
/// from a snapshot of that song's history and session state taken
/// before an operation rebound the conversation elsewhere (Save As,
/// open, new). The live transcript belongs to the new binding and
/// stays untouched; a save failure is shown there without adopting
/// the snapshot as live history. A malformed pre-operation sidecar
/// keeps its bytes untouched. The snapshot's session state is written
/// verbatim: it is the previous song's committed state (in memory
/// when no sidecar existed or a persist failed, on disk otherwise),
/// never the live binding's.
pub(crate) fn append_operation_to_sidecar(
    app: &mut App,
    name: &str,
    mut entries: Vec<HistoryEntry>,
    summary: String,
    session: &SessionState,
    preserve_malformed: bool,
) {
    if preserve_malformed {
        return;
    }
    let summary = summary.trim().to_owned();
    if summary.is_empty() {
        return;
    }
    entries.push(HistoryEntry {
        kind: HistoryKind::Operation,
        text: summary,
        timestamp: super::timestamp::now_timestamp(),
    });
    // A malformed file at the target keeps its bytes and is skipped,
    // exactly like the preserve_malformed path; the snapshot session
    // (not the disk load's) is what a valid or missing file receives.
    if matches!(sidecar::load(&app.dir, name), LoadOutcome::Malformed(_)) {
        return;
    }
    if let Err(message) = write_history_file(&app.dir, name, &entries, session) {
        app.chat.push_entry(
            LineKind::Error,
            format!("Could not save chat history: {message}"),
        );
    }
}

/// Rewrite the bound song's sidecar from the in-memory history. A failure
/// is shown in the tab; the in-memory conversation stays authoritative
/// and the next append retries the save.
fn persist(app: &mut App) {
    persist_inner(app, false);
}

/// Persist the committed session state immediately, but only when the
/// bound song already has a non-malformed sidecar file: the `Ctrl+R`
/// toggle (and its draft commit) must not create a sidecar by itself,
/// and a malformed sidecar's bytes stay untouched until Clear chat.
/// A failure is shown in the tab while the in-memory state stays
/// authoritative; the next history save retries the write.
pub(crate) fn persist_session(app: &mut App) {
    persist_inner(app, true);
}

fn persist_inner(app: &mut App, only_when_sidecar_exists: bool) {
    if app.chat.sidecar_error.is_some() {
        return;
    }
    let Some(name) = app.filename.clone() else {
        return;
    };
    if only_when_sidecar_exists && !sidecar::exists(&app.dir, &name) {
        return;
    }
    if let Err(message) = write_history_file(&app.dir, &name, &app.chat.history, &app.chat.session)
    {
        app.chat.push_entry(
            LineKind::Error,
            format!("Could not save chat history: {message}"),
        );
    }
}

/// Save one song's history to its sidecar file. The in-memory history
/// stays authoritative whether the write succeeds or not.
fn write_history_file(
    directory: &std::path::Path,
    name: &str,
    entries: &[HistoryEntry],
    session: &SessionState,
) -> Result<(), String> {
    sidecar::save(directory, name, entries, session).map_err(|error| error.to_string())
}

/// Clear chat (Ctrl+Shift+X), from any focus, never while running.
/// When the bound song's sidecar file exists — malformed included — the
/// reset asks for confirmation first; without a file there is nothing
/// to lose and the conversation resets immediately.
pub(crate) fn clear(app: &mut App) {
    sync_binding(app);
    if app.chat.run.is_running() {
        return;
    }
    let Some(name) = app.filename.clone() else {
        app.chat.clear_chat();
        return;
    };
    if sidecar::exists(&app.dir, &name) {
        app.dialog = Some(Dialog::confirm(
            format!("Clear chat history for {name}?"),
            &["Clear", "Cancel"],
            ConfirmAction::ClearChat,
        ));
    } else {
        app.chat.clear_chat();
    }
}

/// The confirmed Clear chat: remove the bound song's sidecar file and
/// reset the conversation. A removal failure keeps the conversation
/// (and any malformed block) and is reported in the tab.
pub(crate) fn clear_confirmed(app: &mut App) {
    if let Some(name) = app.filename.clone()
        && let Err(message) = sidecar::remove(&app.dir, &name)
    {
        app.chat.push_entry(
            LineKind::Error,
            format!("Could not clear chat history: {message}"),
        );
        return;
    }
    app.chat.clear_chat();
}
