//! Song file operations: new, open, save, save-as, rename and delete.
//!
//! These are the shared mutations behind both the Songs-tab UI and the
//! HTTPS API. Each one validates its names before any path is joined,
//! writes through the storage layer's atomic temp+rename path, and updates
//! the saved-file binding (`App::filename`) coherently: opening binds the
//! opened name, creating and deleting the open song clear it, Save As and
//! renaming the open song move it. Document content, dirty flag and undo
//! history change only where the operation says so — rename and delete of
//! a non-open song never touch the open document, and UI-only effects
//! (tab switches, selection/preview/tracker resets, status text, dialogs)
//! stay in the UI handlers that call these.
//!
//! Chat history sidecar hooks live beside those binding updates: opening
//! or creating a song rebinds the chat (restoring the opened song's
//! sidecar), Save As onto a brand-new name carries the conversation and
//! moves the sidecar there while Save As onto an existing file resets
//! the target's sidecar, rename moves the sidecar with its song, and
//! delete removes it. Each hook runs only after its primary file action
//! has succeeded.

use std::fs;

use crate::model::library::Library;
use crate::model::song::{
    FORMAT_VERSION, Playback, SONG_FORMAT, Song, SongGenerator, SongMetadata,
};
use crate::storage::{LoadError, load_song, save_song, song_path};

use super::super::app::App;
use super::super::chat;
use super::outputs::OperationOutput;
use super::support::{io_error, same_file};
use super::types::{ConfirmFlags, ConfirmationKind, OperationError, require_confirmation};
use super::validate::validate_file_name;

/// Whether the open song is bound to `name`. The workspace filesystem is
/// case-insensitive (Windows), so binding comparisons must be too: deleting
/// `"open"` while bound to `"Open"` deletes the bound file.
fn is_bound(app: &App, name: &str) -> bool {
    app.filename
        .as_deref()
        .is_some_and(|bound| bound.eq_ignore_ascii_case(name))
}

/// Move `name`'s sidecar onto `new_name`; when the renamed song is the
/// open one, the saved-file binding and the chat binding follow it.
fn move_sidecar_with_song(
    app: &mut App,
    name: &str,
    new_name: &str,
    was_open: bool,
) -> Result<(), OperationError> {
    let moved = chat::sidecar::move_sidecar(&app.dir, name, new_name);
    if was_open {
        app.filename = Some(new_name.to_owned());
        chat::rebind_keep_conversation(app);
    }
    moved.map_err(|message| io_error(format!("cannot move chat history for {name}: {message}")))
}

fn song_not_found(name: &str) -> OperationError {
    OperationError::NotFound {
        resource: format!("song \"{name}\""),
    }
}

fn require_discard(
    app: &App,
    flags: &ConfirmFlags,
    message: impl Into<String>,
) -> Result<(), OperationError> {
    if app.dirty {
        require_confirmation(ConfirmationKind::Discard, flags, message)?;
    }
    Ok(())
}

/// Swap the live document and its binding, clearing the state that belongs
/// to the previous document. View/session resets (selections, preview,
/// tracker, library page) are UI-handler effects and deliberately not
/// touched here.
fn replace_document(app: &mut App, song: Song, filename: Option<String>) {
    app.audio.set_library(&song.libraries);
    app.song = Some(song);
    app.filename = filename;
    app.dirty = false;
    app.undo.clear();
    app.redo.clear();
    app.export_summary = None;
    app.playing = super::super::playback::PlaybackKind::Stopped;
    app.audio.stop();
}

/// Create a fresh untitled song from the built-in library.
pub(crate) fn new_song(
    app: &mut App,
    flags: &ConfirmFlags,
) -> Result<OperationOutput, OperationError> {
    require_discard(app, flags, "creating a new song discards unsaved changes")?;
    let song = fresh_song(&app.builtin);
    replace_document(app, song, None);
    chat::rebind(app);
    Ok(OperationOutput::SongCreated)
}

/// Open the song file `name` from the workspace.
pub(crate) fn open_song(
    app: &mut App,
    name: &str,
    flags: &ConfirmFlags,
) -> Result<OperationOutput, OperationError> {
    validate_file_name(name)?;
    require_discard(
        app,
        flags,
        format!("opening song \"{name}\" discards unsaved changes"),
    )?;
    let path = song_path(&app.dir, name);
    let song = load_song(&path).map_err(|error| match &error {
        LoadError::Io { source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
            song_not_found(name)
        }
        _ => io_error(error.to_string()),
    })?;
    replace_document(app, song, Some(name.to_owned()));
    chat::rebind(app);
    Ok(OperationOutput::SongOpened {
        name: name.to_owned(),
    })
}

/// Save the open song to its bound filename through the atomic write path.
pub(crate) fn save_bound_song(app: &mut App) -> Result<OperationOutput, OperationError> {
    let Some(name) = app.filename.clone() else {
        return Err(OperationError::ValidationFailed {
            message: "song has no filename to save to; use save_song_as with a name".to_owned(),
        });
    };
    write_open_song(app, &name)?;
    app.dirty = false;
    Ok(OperationOutput::SongSaved { name })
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
        app.filename = Some(name.to_owned());
        app.dirty = false;
        chat::rebind_keep_conversation(app);
        return Ok(OperationOutput::SongSavedAs {
            previous_name,
            name: name.to_owned(),
            carried: false,
        });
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
        app.filename = Some(name.to_owned());
        app.dirty = false;
        chat::carry_binding(app);
        moved.map_err(|message| {
            io_error(format!("cannot move chat history for {source}: {message}"))
        })?;
        return Ok(OperationOutput::SongSavedAs {
            previous_name,
            name: name.to_owned(),
            carried: true,
        });
    }
    // Reset path (overwrite-existing, untitled source, malformed
    // source): reset any target sidecar and bind fresh, never loading
    // the target's old history as this song's conversation.
    let sidecar_reset = chat::sidecar::remove(&app.dir, name);
    app.filename = Some(name.to_owned());
    app.dirty = false;
    if sidecar_reset.is_ok() {
        chat::rebind(app);
    } else {
        // The reset failed: bind fresh without loading, so the target's
        // old history can never be adopted as this song's conversation.
        chat::rebind_fresh(app);
    }
    sidecar_reset
        .map_err(|message| io_error(format!("cannot reset chat history for {name}: {message}")))?;
    Ok(OperationOutput::SongSavedAs {
        previous_name,
        name: name.to_owned(),
        carried: false,
    })
}

/// Write the open song to `name` atomically; the song stays bound and dirty
/// exactly as it was when the write fails.
fn write_open_song(app: &App, name: &str) -> Result<(), OperationError> {
    let song = app.song.as_ref().ok_or_else(|| OperationError::NotFound {
        resource: "open song".to_owned(),
    })?;
    let path = song_path(&app.dir, name);
    save_song(&path, song).map_err(|error| io_error(error.to_string()))
}

/// Rename the song file `name` to `new_name`. The open document, its dirty
/// flag and undo state are untouched; renaming the open song moves its
/// saved-file binding to the new name.
pub(crate) fn rename_song(
    app: &mut App,
    name: &str,
    new_name: &str,
    flags: &ConfirmFlags,
) -> Result<OperationOutput, OperationError> {
    validate_file_name(name)?;
    let was_open = is_bound(app, name);
    if name.eq_ignore_ascii_case(new_name) {
        // Same name, or a case-only rename of the same file on the
        // case-insensitive workspace filesystem: never remove-then-rename,
        // which would lose the file when the target is the source itself.
        if name == new_name {
            return Ok(OperationOutput::SongRenamed {
                previous_name: name.to_owned(),
                name: new_name.to_owned(),
                changed: false,
                was_open,
            });
        }
        validate_file_name(new_name)?;
        let source = song_path(&app.dir, name);
        let target = song_path(&app.dir, new_name);
        if !source.is_file() {
            return Err(song_not_found(name));
        }
        fs::rename(&source, &target)
            .map_err(|error| io_error(format!("cannot rename {name}: {error}")))?;
        // Case-only rename: the sidecar is the same file, so its move is
        // a no-op; binding name still follows.
        move_sidecar_with_song(app, name, new_name, was_open)?;
        return Ok(OperationOutput::SongRenamed {
            previous_name: name.to_owned(),
            name: new_name.to_owned(),
            changed: true,
            was_open,
        });
    }
    validate_file_name(new_name)?;
    // Renaming another song onto the bound name would replace the open
    // song's file underneath its live document; the UI refuses existing
    // targets outright, and the operation refuses this one even with the
    // overwrite flag so the binding can never point at foreign content.
    if is_bound(app, new_name) {
        return Err(OperationError::ValidationFailed {
            message: format!(
                "cannot rename song \"{name}\" onto \"{new_name}\": it is the open song"
            ),
        });
    }
    let source = song_path(&app.dir, name);
    let target = song_path(&app.dir, new_name);
    if !source.is_file() {
        return Err(song_not_found(name));
    }
    // A non-ASCII case-only rename also targets the source itself (the
    // ASCII branch above misses it): rename directly, never remove first.
    if same_file(&source, &target) {
        fs::rename(&source, &target)
            .map_err(|error| io_error(format!("cannot rename {name}: {error}")))?;
        move_sidecar_with_song(app, name, new_name, was_open)?;
        return Ok(OperationOutput::SongRenamed {
            previous_name: name.to_owned(),
            name: new_name.to_owned(),
            changed: true,
            was_open,
        });
    }
    if target.exists() {
        require_confirmation(
            ConfirmationKind::Overwrite,
            flags,
            format!("a song named {new_name} already exists"),
        )?;
        fs::remove_file(&target)
            .map_err(|error| io_error(format!("cannot rename {name}: {error}")))?;
    }
    fs::rename(&source, &target)
        .map_err(|error| io_error(format!("cannot rename {name}: {error}")))?;
    // The sidecar moves with its song (replacing any stale target file).
    move_sidecar_with_song(app, name, new_name, was_open)?;
    Ok(OperationOutput::SongRenamed {
        previous_name: name.to_owned(),
        name: new_name.to_owned(),
        changed: true,
        was_open,
    })
}

/// Delete the song file `name`; requires `confirm`. Deleting the open song
/// clears its binding and leaves the document open untitled and unsaved.
pub(crate) fn delete_song(
    app: &mut App,
    name: &str,
    flags: &ConfirmFlags,
) -> Result<OperationOutput, OperationError> {
    validate_file_name(name)?;
    require_confirmation(
        ConfirmationKind::Confirm,
        flags,
        format!("deleting song \"{name}\" requires confirmation"),
    )?;
    let path = song_path(&app.dir, name);
    match fs::remove_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(song_not_found(name));
        }
        Err(error) => return Err(io_error(format!("cannot delete {name}: {error}"))),
    }
    let was_open = is_bound(app, name);
    let sidecar_removed = chat::sidecar::remove(&app.dir, name);
    if was_open {
        app.filename = None;
        app.dirty = true;
        chat::rebind(app);
    }
    sidecar_removed
        .map_err(|message| io_error(format!("cannot remove chat history for {name}: {message}")))?;
    Ok(OperationOutput::SongDeleted {
        name: name.to_owned(),
        was_open,
    })
}

/// A fresh song from the built-ins with preset 0's generator block, exactly
/// as `App::new_song` has always built it.
fn fresh_song(builtin: &Library) -> Song {
    let preset = builtin.presets.first();
    let generator = SongGenerator {
        preset: Some(0),
        seed: rand::random::<u64>(),
        bars: 8,
        share_identical: true,
        speed: preset.map_or(216, |preset| preset.speed),
        meter: crate::model::step::Meter::COMMON,
        step: 16,
        chord: preset.map_or(0, |preset| preset.chord),
        bass: preset.map_or(0, |preset| preset.bass),
        bass_quantize: preset.map_or(14, |preset| preset.bass_quantize),
        bass_final_bar: 8,
        drums: preset.map_or(0, |preset| preset.drums),
        drums_final_bar: 4,
        melo_tone: preset.map_or(0, |preset| preset.melo_tone),
        sub_tone: preset.map_or(0, |preset| preset.sub_tone),
        melo_lowest_note: preset.map_or(28, |preset| preset.melo_lowest_note),
        melo_density: preset.map_or(2, |preset| preset.melo_density),
        melo_use16: preset.is_none_or(|preset| preset.melo_use16),
        transpose: 0,
        layout: preset.map_or(crate::model::layout::Layout::SUB_DRUMS, |preset| {
            preset.layout
        }),
    };
    Song {
        format: SONG_FORMAT.to_owned(),
        version: FORMAT_VERSION,
        libraries: builtin.clone(),
        metadata: SongMetadata::default(),
        generator,
        patterns: Vec::new(),
        arrangement: Vec::new(),
        playback: Playback {
            looping: true,
            play_start: 0,
            play_end: 0,
        },
    }
}
