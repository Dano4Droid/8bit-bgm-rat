//! API undo/redo over the GUI whole-song snapshot stacks (ticket 06).
//!
//! The guards run here, in the operation layer, before delegating to
//! the GUI `undo`/`redo` methods: the GUI path clears tracker spans
//! before either of its checks, so a refused API call must never reach
//! it. A refusal therefore changes nothing at all — document, stacks,
//! dirty flag and tracker spans all survive. A success inherits the
//! GUI restore semantics exactly (whole-song restore, always dirty,
//! redo cleared by the next snapshot-producing mutation, cap
//! unchanged); snapshots carry no labels, so the result summaries stay
//! generic encoder literals and the operation summary is `None`,
//! keeping API undo/redo out of chat-history recording.

use super::super::app::App;
use super::outputs::OperationOutput;
use super::outputs_app::AppOutput;
use super::support::validation_failed;
use super::types::OperationError;

/// Undo the last snapshot-producing operation. An empty undo stack or
/// a running transport refuses with `validation_failed` and no side
/// effects.
pub(crate) fn undo(app: &mut App) -> Result<OperationOutput, OperationError> {
    if app.undo.is_empty() {
        return Err(validation_failed("nothing to undo"));
    }
    if app.is_playing() {
        return Err(validation_failed("cannot undo while playback is running"));
    }
    app.undo();
    Ok(OperationOutput::App(AppOutput::UndoPerformed))
}

/// Reapply the last undone operation. An empty redo stack or a running
/// transport refuses with `validation_failed` and no side effects.
pub(crate) fn redo(app: &mut App) -> Result<OperationOutput, OperationError> {
    if app.redo.is_empty() {
        return Err(validation_failed("nothing to redo"));
    }
    if app.is_playing() {
        return Err(validation_failed("cannot redo while playback is running"));
    }
    app.redo();
    Ok(OperationOutput::App(AppOutput::RedoPerformed))
}
