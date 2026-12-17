//! Shared lookups for the document-mutation operation modules: the open
//! song and its patterns are named by stable ids, and a missing one is a
//! structured `not_found`, never a silent skip (UI wrappers decide whether
//! to surface or swallow that error, as their handlers always have).

use crate::model::ids::PatternId;
use crate::model::song::{Pattern, Song};

use super::super::app::App;
use super::types::OperationError;

/// How an operation handles its undo snapshot. `Fresh` calls take (or skip)
/// a snapshot under the operation's own rule; `Session` calls come from a
/// tracker editor session that already pushed its one snapshot through the
/// handler's `ensure_push`, so the apply must never push again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SnapshotMode {
    Fresh,
    Session,
}

/// The open song, or `not_found` when no song is open.
pub(crate) fn open_song(app: &App) -> Result<&Song, OperationError> {
    app.song.as_ref().ok_or_else(|| OperationError::NotFound {
        resource: "open song".to_owned(),
    })
}

/// The open song mutably, or `not_found` when no song is open.
pub(crate) fn open_song_mut(app: &mut App) -> Result<&mut Song, OperationError> {
    app.song.as_mut().ok_or_else(|| OperationError::NotFound {
        resource: "open song".to_owned(),
    })
}

/// The pool pattern with `pattern_id`, or `not_found`.
pub(crate) fn pattern(song: &Song, pattern_id: PatternId) -> Result<&Pattern, OperationError> {
    song.pattern(pattern_id)
        .ok_or_else(|| OperationError::NotFound {
            resource: format!("pattern {pattern_id}"),
        })
}

/// Validate a step index inside a pattern's 16 steps.
pub(crate) fn validate_step_index(step: usize) -> Result<(), OperationError> {
    if step >= crate::model::song::PATTERN_STEPS {
        return Err(validation_failed(format!(
            "step {step} is out of range 0..={}",
            crate::model::song::PATTERN_STEPS - 1
        )));
    }
    Ok(())
}

/// The open song's pattern mutably, or `not_found`.
pub(crate) fn pattern_mut(
    app: &mut App,
    pattern_id: PatternId,
) -> Result<&mut Pattern, OperationError> {
    open_song_mut(app)?
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == pattern_id)
        .ok_or_else(|| OperationError::NotFound {
            resource: format!("pattern {pattern_id}"),
        })
}

/// The name of the open song's pattern with `pattern_id`, or `not_found`.
pub(crate) fn pattern_name(app: &App, pattern_id: PatternId) -> Result<String, OperationError> {
    Ok(pattern(open_song(app)?, pattern_id)?.name.clone())
}

/// The distinct pattern ids the arrangement references, in order.
pub(crate) fn distinct_arrangement_ids(app: &App) -> Vec<crate::model::ids::PatternId> {
    let Some(song) = app.song.as_ref() else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for id in &song.arrangement {
        if !ids.contains(id) {
            ids.push(*id);
        }
    }
    ids
}

/// Whether two paths resolve to the same file (a case-only rename on the
/// case-insensitive workspace filesystem, ASCII or not).
pub(crate) fn same_file(left: &std::path::Path, right: &std::path::Path) -> bool {
    left.canonicalize()
        .ok()
        .zip(right.canonicalize().ok())
        .is_some_and(|(left, right)| left == right)
}

/// Whether the open song is bound to `name`. The workspace filesystem is
/// case-insensitive (Windows), so binding comparisons must be too: deleting
/// `"open"` while bound to `"Open"` deletes the bound file.
pub(crate) fn is_bound(app: &App, name: &str) -> bool {
    app.filename
        .as_deref()
        .is_some_and(|bound| bound.eq_ignore_ascii_case(name))
}

/// An `io_error` error with `message`, for workspace file failures.
pub(crate) fn io_error(message: impl Into<String>) -> OperationError {
    OperationError::Io {
        message: message.into(),
    }
}

/// A `validation_failed` error with `message`.
pub(crate) fn validation_failed(message: impl Into<String>) -> OperationError {
    OperationError::ValidationFailed {
        message: message.into(),
    }
}
