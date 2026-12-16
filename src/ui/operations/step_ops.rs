//! Step-level document edits: lane notes, cell/timing clears and block
//! delete/transpose. Timing and lane-control overrides live in
//! [`super::timing_ops`].
//!
//! Fresh operations snapshot only when the document actually changes —
//! except block delete, which like the manual handler always snapshots.
//! Transpose keeps its carve-out (no snapshot, dirty only on a real pitch
//! change, refused while playing).

use crate::model::ids::PatternId;
use crate::model::note::LaneNote;
use crate::model::step::{Lane, LaneStep};

use super::super::app::App;
use super::outputs::OperationOutput;
use super::support::{
    open_song, pattern, pattern_mut, pattern_name, validate_step_index, validation_failed,
};
use super::types::OperationError;

fn validate_range(start_step: usize, end_step: usize) -> Result<(), OperationError> {
    validate_step_index(start_step)?;
    validate_step_index(end_step)?;
    if start_step > end_step {
        return Err(validation_failed(format!(
            "step range {start_step}..={end_step} is reversed"
        )));
    }
    Ok(())
}

/// Write one lane cell's note, preserving its controls (grid entry rule).
pub(crate) fn set_step_lane_note(
    app: &mut App,
    pattern_id: PatternId,
    step: usize,
    lane: Lane,
    note: LaneNote,
) -> Result<OperationOutput, OperationError> {
    validate_step_index(step)?;
    if let LaneNote::Pitch(pitch) = note
        && pitch > crate::model::note::NOTE_MAX
    {
        return Err(validation_failed(format!(
            "pitch {pitch} is out of range 0..={}",
            crate::model::note::NOTE_MAX
        )));
    }
    if let LaneNote::DrumKey(key) = note
        && open_song(app)?
            .libraries
            .instrument_by_key(key.get())
            .is_none()
    {
        return Err(validation_failed(format!(
            "no drum instrument is mapped to key {}",
            key.json()
        )));
    }
    let name = pattern_name(app, pattern_id)?;
    let current = pattern(open_song(app)?, pattern_id)?.steps[step]
        .lane(lane)
        .note;
    if current == note {
        return Ok(OperationOutput::StepLaneNoteSet {
            pattern_id,
            name,
            step,
            lane,
            note,
            changed: false,
        });
    }
    app.push_undo();
    pattern_mut(app, pattern_id)?.steps[step]
        .lane_mut(lane)
        .note = note;
    app.mark_edited();
    Ok(OperationOutput::StepLaneNoteSet {
        pattern_id,
        name,
        step,
        lane,
        note,
        changed: true,
    })
}

/// Reset one lane cell to a fully inherited hold (backspace clear rule).
pub(crate) fn clear_step_lane(
    app: &mut App,
    pattern_id: PatternId,
    step: usize,
    lane: Lane,
) -> Result<OperationOutput, OperationError> {
    validate_step_index(step)?;
    let name = pattern_name(app, pattern_id)?;
    let current = *pattern(open_song(app)?, pattern_id)?.steps[step].lane(lane);
    if current == LaneStep::hold() {
        return Ok(OperationOutput::StepLaneCleared {
            pattern_id,
            name,
            step,
            lane,
            changed: false,
        });
    }
    app.push_undo();
    *pattern_mut(app, pattern_id)?.steps[step].lane_mut(lane) = LaneStep::hold();
    app.mark_edited();
    Ok(OperationOutput::StepLaneCleared {
        pattern_id,
        name,
        step,
        lane,
        changed: true,
    })
}

/// Clear a step's three timing overrides (control-column backspace rule).
pub(crate) fn clear_step_timing(
    app: &mut App,
    pattern_id: PatternId,
    step: usize,
) -> Result<OperationOutput, OperationError> {
    validate_step_index(step)?;
    let name = pattern_name(app, pattern_id)?;
    let row = &pattern(open_song(app)?, pattern_id)?.steps[step];
    if row.speed.is_none() && row.meter.is_none() && row.step.is_none() {
        return Ok(OperationOutput::StepTimingCleared {
            pattern_id,
            name,
            step,
            changed: false,
        });
    }
    app.push_undo();
    let row = &mut pattern_mut(app, pattern_id)?.steps[step];
    row.speed = None;
    row.meter = None;
    row.step = None;
    app.mark_edited();
    Ok(OperationOutput::StepTimingCleared {
        pattern_id,
        name,
        step,
        changed: true,
    })
}

/// Delete a rectangular step block, preserving step 0's timing when
/// `include_timing` clears timing. Always snapshots and marks dirty, like
/// the manual block delete.
pub(crate) fn delete_step_range(
    app: &mut App,
    pattern_id: PatternId,
    start_step: usize,
    end_step: usize,
    lanes: &[Lane],
    include_timing: bool,
) -> Result<OperationOutput, OperationError> {
    validate_range(start_step, end_step)?;
    if lanes.is_empty() && !include_timing {
        return Err(validation_failed(
            "nothing to delete: lanes is empty and include_timing is false",
        ));
    }
    let name = pattern_name(app, pattern_id)?;
    app.push_undo();
    let found = pattern_mut(app, pattern_id)?;
    for step in start_step..=end_step {
        let row = &mut found.steps[step];
        if include_timing && step != 0 {
            row.speed = None;
            row.meter = None;
            row.step = None;
        }
        for lane in lanes {
            *row.lane_mut(*lane) = LaneStep::hold();
        }
    }
    app.mark_edited();
    Ok(OperationOutput::StepRangeDeleted {
        pattern_id,
        name,
        start_step,
        end_step,
        lanes: lanes.to_vec(),
        include_timing,
    })
}

/// Transpose pitched notes in a block by `delta`, clamped to `0..=59`.
/// Carve-out: no snapshot; dirty (and marker clearing) only when a pitch
/// actually changes; refused while playing.
pub(crate) fn transpose_step_range(
    app: &mut App,
    pattern_id: PatternId,
    start_step: usize,
    end_step: usize,
    lanes: &[Lane],
    delta: i32,
) -> Result<OperationOutput, OperationError> {
    if app.is_playing() {
        return Err(OperationError::Forbidden {
            message: "cannot transpose while playing".to_owned(),
        });
    }
    validate_range(start_step, end_step)?;
    if lanes.is_empty() {
        return Err(validation_failed("lanes must not be empty"));
    }
    let name = pattern_name(app, pattern_id)?;
    let found = pattern(open_song(app)?, pattern_id)?;
    let mut updates: Vec<(usize, Lane, LaneNote)> = Vec::new();
    for step in start_step..=end_step {
        let row = &found.steps[step];
        for lane in lanes {
            if let LaneNote::Pitch(pitch) = row.lane(*lane).note {
                let target = (i32::from(pitch) + delta).clamp(0, 59) as u8;
                if target != pitch {
                    updates.push((step, *lane, LaneNote::Pitch(target)));
                }
            }
        }
    }
    let changed_count = updates.len();
    if changed_count > 0 {
        let found = pattern_mut(app, pattern_id)?;
        for (step, lane, note) in updates {
            found.steps[step].lane_mut(lane).note = note;
        }
        app.mark_edited();
        app.markers.clear();
    }
    Ok(OperationOutput::StepRangeTransposed {
        pattern_id,
        name,
        start_step,
        end_step,
        lanes: lanes.to_vec(),
        delta,
        changed_count,
    })
}
