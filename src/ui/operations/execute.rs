//! Operation execution: the one entry point UI handlers and the API call.
//!
//! Reads never touch app state. Document mutations keep the existing
//! per-operation undo/dirty semantics of the handlers they replace (one
//! snapshot, then `mark_edited`) and return summary facts; UI-only follow-ups
//! (selection fixes, status text, dialogs) stay in the calling handler.

use crate::model::ids::PatternId;
use crate::storage::{list_songs, load_song, song_path};

use super::super::app::App;
use super::super::songs::SongRow;
use super::file_ops;
use super::types::{
    ConfirmationKind, OperationError, OperationOutput, OperationRequest, require_confirmation,
};
use super::validate::validate_pattern_name;

/// Execute one operation against the live app.
pub fn execute(
    app: &mut App,
    request: OperationRequest,
) -> Result<OperationOutput, OperationError> {
    match request {
        OperationRequest::ListSongs => song_list(app).map(OperationOutput::SongList),
        OperationRequest::RenamePattern { pattern_id, name } => {
            rename_pattern(app, pattern_id, &name)
        }
        OperationRequest::DeletePattern { pattern_id, flags } => {
            delete_pattern(app, pattern_id, &flags)
        }
        OperationRequest::NewSong { flags } => file_ops::new_song(app, &flags),
        OperationRequest::OpenSong { name, flags } => file_ops::open_song(app, &name, &flags),
        OperationRequest::SaveSong => file_ops::save_bound_song(app),
        OperationRequest::SaveSongAs { name, flags } => file_ops::save_song_as(app, &name, &flags),
        OperationRequest::RenameSong {
            name,
            new_name,
            flags,
        } => file_ops::rename_song(app, &name, &new_name, &flags),
        OperationRequest::DeleteSong { name, flags } => file_ops::delete_song(app, &name, &flags),
    }
}

/// Every song file in the workspace with its table metadata. An unreadable
/// song still lists, with empty metadata, exactly as the Songs table showed.
fn song_list(app: &App) -> Result<Vec<SongRow>, OperationError> {
    let entries = list_songs(&app.dir).map_err(|error| OperationError::Io {
        message: error.to_string(),
    })?;
    let mut rows = Vec::with_capacity(entries.len());
    for entry in entries {
        let path = song_path(&app.dir, &entry.name);
        let (title, bpm, bars, patterns) = match load_song(&path) {
            Ok(song) => (
                song.metadata.title.clone(),
                Some(28800 / song.generator.speed.max(1)),
                song.arrangement.len(),
                song.patterns.len(),
            ),
            Err(_) => (String::new(), None, 0, 0),
        };
        rows.push(SongRow {
            name: entry.name,
            title,
            bpm,
            bars,
            patterns,
            modified: entry.modified,
        });
    }
    Ok(rows)
}

fn rename_pattern(
    app: &mut App,
    pattern_id: PatternId,
    name: &str,
) -> Result<OperationOutput, OperationError> {
    let Some(current) = app
        .song
        .as_ref()
        .ok_or_else(|| OperationError::NotFound {
            resource: "open song".to_owned(),
        })?
        .pattern(pattern_id)
        .map(|pattern| pattern.name.clone())
    else {
        return Err(OperationError::NotFound {
            resource: format!("pattern {pattern_id}"),
        });
    };
    // An unchanged name is a no-op before validation, snapshot and dirty
    // marking — the semantics the rename prompt has always had, so a stored
    // overlong name can still be confirmed as-is.
    if current == name {
        return Ok(OperationOutput::PatternRenamed {
            pattern_id,
            previous_name: current,
            name: name.to_owned(),
            changed: false,
        });
    }
    validate_pattern_name(name)?;
    app.push_undo();
    if let Some(pattern) = app
        .song
        .as_mut()
        .and_then(|song| song.patterns.iter_mut().find(|p| p.id == pattern_id))
    {
        pattern.name = name.to_owned();
    }
    app.mark_edited();
    Ok(OperationOutput::PatternRenamed {
        pattern_id,
        previous_name: current,
        name: name.to_owned(),
        changed: true,
    })
}

fn delete_pattern(
    app: &mut App,
    pattern_id: PatternId,
    flags: &super::types::ConfirmFlags,
) -> Result<OperationOutput, OperationError> {
    let (name, uses) = {
        let song = app.song.as_ref().ok_or_else(|| OperationError::NotFound {
            resource: "open song".to_owned(),
        })?;
        let pattern = song
            .pattern(pattern_id)
            .ok_or_else(|| OperationError::NotFound {
                resource: format!("pattern {pattern_id}"),
            })?;
        let uses = song
            .arrangement
            .iter()
            .filter(|slot| **slot == pattern_id)
            .count();
        (pattern.name.clone(), uses)
    };
    if uses > 0 {
        require_confirmation(
            ConfirmationKind::Confirm,
            flags,
            format!("pattern \"{name}\" is used by {uses} arrangement slot(s)"),
        )?;
    }
    app.push_undo();
    let removed_slots = {
        let Some(song) = app.song.as_mut() else {
            return Err(OperationError::NotFound {
                resource: "open song".to_owned(),
            });
        };
        song.patterns.retain(|pattern| pattern.id != pattern_id);
        let before = song.arrangement.len();
        song.arrangement.retain(|slot| *slot != pattern_id);
        before - song.arrangement.len()
    };
    app.clamp_play_range();
    app.mark_edited();
    Ok(OperationOutput::PatternDeleted {
        pattern_id,
        name,
        removed_slots,
    })
}
