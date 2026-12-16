//! Tracker lane-cell edits: write a lane note, clear one, or clear a step's
//! timing — each delegated to the shared operation layer, which owns the
//! snapshot-on-change and dirty rules. The cursor decisions (which lane,
//! which step, whether to advance) stay here with the grid handler.

use crate::model::note::LaneNote;
use crate::model::step::Lane;

use super::super::super::app::App;
use super::super::range;
use crate::ui::operations::{OperationOutput, OperationRequest, execute};

fn tracker_pattern(app: &App) -> Option<crate::model::ids::PatternId> {
    app.tracker.as_ref().map(|tracker| tracker.pattern_id)
}

/// Write one lane cell's note (preserving its controls), snapshotting only
/// when it changes. Returns whether the cell changed.
pub(super) fn write_lane_note(app: &mut App, lane: Lane, step: usize, note: LaneNote) -> bool {
    let Some(pattern_id) = tracker_pattern(app) else {
        return false;
    };
    match execute(
        app,
        OperationRequest::SetStepLaneNote {
            pattern_id,
            step,
            lane,
            note,
        },
    ) {
        Ok(OperationOutput::StepLaneNoteSet { changed, .. }) => {
            if changed {
                app.tracker_lane_tone = super::super::current_lane_tone(app);
            }
            changed
        }
        _ => false,
    }
}

/// Reset one lane cell to a fully inherited hold. Returns whether it changed.
fn clear_lane(app: &mut App, lane: Lane, step: usize) -> bool {
    let Some(pattern_id) = tracker_pattern(app) else {
        return false;
    };
    match execute(
        app,
        OperationRequest::ClearStepLane {
            pattern_id,
            step,
            lane,
        },
    ) {
        Ok(OperationOutput::StepLaneCleared { changed, .. }) => {
            if changed {
                app.tracker_lane_tone = super::super::current_lane_tone(app);
            }
            changed
        }
        _ => false,
    }
}

/// Clear a step's timing overrides. Returns whether anything was cleared.
fn clear_timing(app: &mut App, step: usize) -> bool {
    let Some(pattern_id) = tracker_pattern(app) else {
        return false;
    };
    matches!(
        execute(app, OperationRequest::ClearStepTiming { pattern_id, step },),
        Ok(OperationOutput::StepTimingCleared { changed: true, .. })
    )
}

pub(super) fn backspace(app: &mut App) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    if tracker.range_anchor.is_some() {
        range::delete_block(app);
        return;
    }
    let step = tracker.cursor_step;
    if step >= crate::model::song::PATTERN_STEPS {
        super::advance(app, -1);
        return;
    }
    if tracker.column == 0 {
        if clear_timing(app, step) {
            super::advance(app, -1);
        }
        return;
    }
    let Some(lane) = tracker.cursor_lane() else {
        return;
    };
    if clear_lane(app, lane, step) {
        super::advance(app, -1);
    }
}
