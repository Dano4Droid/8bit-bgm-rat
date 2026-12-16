//! Song-level and pool-pattern document edits: metadata, pattern
//! create/copy/move and regen rows.
//!
//! Each operation follows the manual action's rule exactly — one undo
//! snapshot and a dirty mark when the document actually changes, a no-op
//! result when it does not. Pattern layout overrides and chord spans live
//! in [`super::context_ops`], whose session applies serve the tracker
//! editors.

use crate::model::ids::PatternId;
use crate::model::song::{PATTERN_STEPS, Pattern, RowChoice};
use crate::model::step::Step;

use super::super::app::App;
use super::outputs::OperationOutput;
use super::support::{open_song, open_song_mut, pattern, validation_failed};
use super::types::{OperationError, RegenLane};
use super::validate::validate_pattern_name;

/// Set the open song's free-form metadata fields; `None` leaves a field alone.
pub(crate) fn set_song_metadata(
    app: &mut App,
    title: Option<String>,
    author: Option<String>,
    notes: Option<String>,
) -> Result<OperationOutput, OperationError> {
    let current = open_song(app)?.metadata.clone();
    let next_title = title.unwrap_or_else(|| current.title.clone());
    let next_author = author.unwrap_or_else(|| current.author.clone());
    let next_notes = notes.unwrap_or_else(|| current.notes.clone());
    let changed =
        next_title != current.title || next_author != current.author || next_notes != current.notes;
    if changed {
        app.push_undo();
        let metadata = &mut open_song_mut(app)?.metadata;
        metadata.title = next_title.clone();
        metadata.author = next_author.clone();
        metadata.notes = next_notes.clone();
        app.mark_edited();
    }
    Ok(OperationOutput::SongMetadataUpdated {
        title: next_title,
        author: next_author,
        notes: next_notes,
        changed,
    })
}

/// Append a new empty pattern; `name: None` mirrors the Song page's
/// `Pattern {len + 1}` default.
pub(crate) fn new_pattern(
    app: &mut App,
    name: Option<String>,
) -> Result<OperationOutput, OperationError> {
    let song = open_song(app)?;
    let name = match name {
        Some(name) => {
            validate_pattern_name(&name)?;
            name
        }
        None => format!("Pattern {}", song.patterns.len() + 1),
    };
    let pattern_id = song.patterns.iter().map(|p| p.id).max().unwrap_or(0) + 1;
    app.push_undo();
    let song = open_song_mut(app)?;
    song.patterns.push(Pattern {
        id: pattern_id,
        name: name.clone(),
        chord_spans: Vec::new(),
        layout: None,
        origin: None,
        steps: vec![Step::empty(); PATTERN_STEPS],
    });
    app.mark_edited();
    Ok(OperationOutput::PatternCreated { pattern_id, name })
}

/// Clone a pool pattern under a new id with `"*"` appended to its name.
pub(crate) fn copy_pattern(
    app: &mut App,
    pattern_id: PatternId,
) -> Result<OperationOutput, OperationError> {
    let source = pattern(open_song(app)?, pattern_id)?.clone();
    let new_id = open_song(app)?
        .patterns
        .iter()
        .map(|p| p.id)
        .max()
        .unwrap_or(0)
        + 1;
    app.push_undo();
    let mut copy = source.clone();
    copy.id = new_id;
    copy.name = format!("{}*", source.name);
    let name = copy.name.clone();
    open_song_mut(app)?.patterns.push(copy);
    app.mark_edited();
    Ok(OperationOutput::PatternCopied {
        pattern_id: new_id,
        source_pattern_id: pattern_id,
        name,
        source_name: source.name,
    })
}

/// Move a pool pattern to `to_index` in pool order (remove + insert, as the
/// manual pool move does).
pub(crate) fn move_pattern(
    app: &mut App,
    pattern_id: PatternId,
    to_index: usize,
) -> Result<OperationOutput, OperationError> {
    let song = open_song(app)?;
    let from = song
        .patterns
        .iter()
        .position(|p| p.id == pattern_id)
        .ok_or_else(|| OperationError::NotFound {
            resource: format!("pattern {pattern_id}"),
        })?;
    let name = song.patterns[from].name.clone();
    if to_index >= song.patterns.len() {
        return Err(validation_failed(format!(
            "pattern index {to_index} is out of range for {} pattern(s)",
            song.patterns.len()
        )));
    }
    if from == to_index {
        return Ok(OperationOutput::PatternMoved {
            pattern_id,
            name,
            from,
            to: to_index,
            changed: false,
        });
    }
    app.push_undo();
    let song = open_song_mut(app)?;
    let moved = song.patterns.remove(from);
    song.patterns.insert(to_index, moved);
    app.mark_edited();
    Ok(OperationOutput::PatternMoved {
        pattern_id,
        name,
        from,
        to: to_index,
        changed: true,
    })
}

/// Flip a generated pattern's stored regen row for `lane`; a hand-made
/// pattern has no origin and is a no-op.
pub(crate) fn toggle_regen_row(
    app: &mut App,
    pattern_id: PatternId,
    lane: RegenLane,
) -> Result<OperationOutput, OperationError> {
    let found = pattern(open_song(app)?, pattern_id)?;
    let name = found.name.clone();
    let Some(origin) = found.origin.as_ref() else {
        return Ok(OperationOutput::PatternRegenRowToggled {
            pattern_id,
            name,
            lane,
            row: None,
            changed: false,
        });
    };
    let current = match lane {
        RegenLane::Bass => origin.bass_row,
        RegenLane::Drums => origin.drums_row,
    };
    let next = match current {
        RowChoice::Basic => RowChoice::Final,
        RowChoice::Final => RowChoice::Basic,
    };
    app.push_undo();
    let target = open_song_mut(app)?
        .patterns
        .iter_mut()
        .find(|p| p.id == pattern_id)
        .and_then(|p| p.origin.as_mut())
        .ok_or_else(|| OperationError::NotFound {
            resource: format!("pattern {pattern_id}"),
        })?;
    match lane {
        RegenLane::Bass => target.bass_row = next,
        RegenLane::Drums => target.drums_row = next,
    }
    app.mark_edited();
    Ok(OperationOutput::PatternRegenRowToggled {
        pattern_id,
        name,
        lane,
        row: Some(next),
        changed: true,
    })
}
