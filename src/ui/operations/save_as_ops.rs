//! Save the open song under a name: the plain save onto the bound
//! name, the overwrite-existing reset, and the brand-new-target carry
//! of the live chat. Split out of [`super::file_ops`] so that file
//! stays within its size ceiling; the classification, sidecar hooks
//! and summary-routing marker (`carried`) live here.

use crate::storage::{save_song, song_path};

use super::super::app::App;
use super::super::chat;
use super::outputs::OperationOutput;
use super::outputs_file::FileOutput;
use super::support::{io_error, is_bound};
use super::types::{ConfirmFlags, ConfirmationKind, OperationError, require_confirmation};
use super::validate::validate_file_name;

/// Bind the saved file under `name` and clear dirty: every successful
/// song write through Save As ends bound to the written name.
fn bind_saved(app: &mut App, name: &str) {
    app.filename = Some(name.to_owned());
    app.dirty = false;
}

/// The Save As result, with the internal carried marker for summary
/// routing (`true` only for the brand-new-target carry).
fn saved_as(previous_name: Option<String>, name: &str, carried: bool) -> OperationOutput {
    OperationOutput::File(FileOutput::SongSavedAs {
        previous_name,
        name: name.to_owned(),
        carried,
    })
}

/// Save the open song under `name` and bind to it, classified by the
/// target song file before the write: onto the bound name is a plain
/// save, onto any other existing file needs `overwrite` and resets,
/// and onto a brand-new name carries the live chat (sidecar moved,
/// run and drafts untouched).
pub(crate) fn save_song_as(
    app: &mut App,
    name: &str,
    flags: &ConfirmFlags,
) -> Result<OperationOutput, OperationError> {
    validate_file_name(name)?;
    let previous_name = app.filename.clone();
    // Saving onto the bound name (in any letter case) is a plain save.
    // Any other existing song file makes this an overwrite; a stale
    // sidecar with no song file does not.
    let onto_bound_name = is_bound(app, name);
    let onto_existing_file = !onto_bound_name && song_path(&app.dir, name).exists();
    if onto_existing_file {
        require_confirmation(
            ConfirmationKind::Overwrite,
            flags,
            format!("a song named {name} already exists"),
        )?;
    }
    write_open_song(app, name)?;
    if onto_bound_name {
        bind_saved(app, name);
        chat::rebind_keep_conversation(app);
        return Ok(saved_as(previous_name, name, false));
    }
    // Brand-new carry: a bound source with a non-malformed sidecar.
    // An untitled source has nothing to carry, and a malformed source
    // sidecar stays preserved under its own name — both fall through
    // to the reset path below.
    let carry_source = previous_name.clone().filter(|_| !onto_existing_file);
    let source_malformed = carry_source.as_deref().is_some_and(|source| {
        matches!(
            chat::sidecar::load(&app.dir, source),
            chat::sidecar::LoadOutcome::Malformed(_)
        )
    });
    if let Some(source) = carry_source.filter(|_| !source_malformed) {
        // Move first, then bind before reporting any failure: the song
        // is saved and bound, and the conversation, session state,
        // drafts and any active run stay live with the new name. The
        // error propagates to the caller (and no summary records for
        // the failed operation) instead of resetting anything.
        let moved = chat::sidecar::move_sidecar(&app.dir, &source, name);
        bind_saved(app, name);
        chat::carry_binding(app);
        moved.map_err(|message| {
            io_error(format!("cannot move chat history for {source}: {message}"))
        })?;
        return Ok(saved_as(previous_name, name, true));
    }
    // Reset path (overwrite-existing, untitled source, malformed
    // source): reset any target sidecar and bind fresh, never loading
    // the target's old history as this song's conversation.
    let sidecar_reset = chat::sidecar::remove(&app.dir, name);
    bind_saved(app, name);
    if sidecar_reset.is_ok() {
        chat::rebind(app);
    } else {
        // The reset failed: bind fresh without loading, so the target's
        // old history can never be adopted as this song's conversation.
        chat::rebind_fresh(app);
    }
    sidecar_reset
        .map_err(|message| io_error(format!("cannot reset chat history for {name}: {message}")))?;
    Ok(saved_as(previous_name, name, false))
}

/// Write the open song to `name` atomically; the song stays bound and dirty
/// exactly as it was when the write fails.
pub(crate) fn write_open_song(app: &App, name: &str) -> Result<(), OperationError> {
    let song = app.song.as_ref().ok_or_else(|| OperationError::NotFound {
        resource: "open song".to_owned(),
    })?;
    let path = song_path(&app.dir, name);
    save_song(&path, song).map_err(|error| io_error(error.to_string()))
}
