//! Step timing overrides and lane-control overrides, field by field.
//!
//! Fresh operations snapshot only when a field actually changes. The
//! tracker params popup calls the `*_session` applies after its handler
//! took the session snapshot; those never push and mark dirty on every
//! write, exactly as the popup's old `set_step`/`set_lane` helpers did.

use crate::model::ids::{PatternId, ToneId};
use crate::model::note::{STEP_DENOMINATORS, STEP_SPEED_MAX, STEP_SPEED_MIN};
use crate::model::step::{Lane, Meter};

use super::super::app::App;
use super::outputs::OperationOutput;
use super::support::{
    SnapshotMode, open_song, pattern, pattern_mut, pattern_name, validate_step_index,
    validation_failed,
};
use super::types::{OperationError, OverrideField};

fn apply_field<T: Copy + PartialEq>(current: Option<T>, field: OverrideField<T>) -> Option<T> {
    match field {
        OverrideField::Unchanged => current,
        OverrideField::Set(value) => Some(value),
        OverrideField::Clear => None,
    }
}

/// Set/clear step timing overrides field by field (fresh mode).
pub(crate) fn set_step_timing(
    app: &mut App,
    pattern_id: PatternId,
    step: usize,
    speed: OverrideField<u16>,
    meter: OverrideField<Meter>,
    step_denominator: OverrideField<u8>,
) -> Result<OperationOutput, OperationError> {
    apply_step_timing(
        app,
        pattern_id,
        step,
        speed,
        meter,
        step_denominator,
        SnapshotMode::Fresh,
    )
}

/// Session-mode timing apply for the params popup (see module docs).
pub(crate) fn set_step_timing_session(
    app: &mut App,
    pattern_id: PatternId,
    step: usize,
    speed: OverrideField<u16>,
    meter: OverrideField<Meter>,
    step_denominator: OverrideField<u8>,
) -> Result<OperationOutput, OperationError> {
    apply_step_timing(
        app,
        pattern_id,
        step,
        speed,
        meter,
        step_denominator,
        SnapshotMode::Session,
    )
}

fn apply_step_timing(
    app: &mut App,
    pattern_id: PatternId,
    step: usize,
    speed: OverrideField<u16>,
    meter: OverrideField<Meter>,
    step_denominator: OverrideField<u8>,
    mode: SnapshotMode,
) -> Result<OperationOutput, OperationError> {
    validate_step_index(step)?;
    if let OverrideField::Set(value) = speed
        && !(STEP_SPEED_MIN..=STEP_SPEED_MAX).contains(&value)
    {
        return Err(validation_failed(format!(
            "speed {value} is out of range {STEP_SPEED_MIN}..={STEP_SPEED_MAX}"
        )));
    }
    if let OverrideField::Set(value) = meter {
        if !value.is_valid() {
            return Err(validation_failed(format!(
                "meter {}/{} is not an allowed meter",
                value.num, value.den
            )));
        }
        if step != 0 {
            return Err(validation_failed("Beat can only change on a bar start"));
        }
    }
    if let OverrideField::Set(value) = step_denominator
        && !STEP_DENOMINATORS.contains(&value)
    {
        return Err(validation_failed(format!(
            "step denominator {value} is not an allowed step note"
        )));
    }
    let name = pattern_name(app, pattern_id)?;
    let row = &pattern(open_song(app)?, pattern_id)?.steps[step];
    let (next_speed, next_meter, next_den) = (
        apply_field(row.speed, speed),
        apply_field(row.meter, meter),
        apply_field(row.step, step_denominator),
    );
    let changed = (next_speed, next_meter, next_den) != (row.speed, row.meter, row.step);
    if mode == SnapshotMode::Fresh && !changed {
        return Ok(OperationOutput::StepTimingUpdated {
            pattern_id,
            name,
            step,
            speed: next_speed,
            meter: next_meter,
            step_denominator: next_den,
            changed: false,
        });
    }
    if mode == SnapshotMode::Fresh {
        app.push_undo();
    }
    let row = &mut pattern_mut(app, pattern_id)?.steps[step];
    row.speed = next_speed;
    row.meter = next_meter;
    row.step = next_den;
    app.mark_edited();
    Ok(OperationOutput::StepTimingUpdated {
        pattern_id,
        name,
        step,
        speed: next_speed,
        meter: next_meter,
        step_denominator: next_den,
        changed,
    })
}

/// The three lane-control override fields, travelling together.
struct LaneControlFields {
    tone: OverrideField<ToneId>,
    volume: OverrideField<u8>,
    gate: OverrideField<u8>,
}

/// Set/clear lane controls field by field (fresh mode).
pub(crate) fn set_lane_controls(
    app: &mut App,
    pattern_id: PatternId,
    step: usize,
    lane: Lane,
    tone: OverrideField<ToneId>,
    volume: OverrideField<u8>,
    gate: OverrideField<u8>,
) -> Result<OperationOutput, OperationError> {
    apply_lane_controls(
        app,
        pattern_id,
        step,
        lane,
        LaneControlFields { tone, volume, gate },
        SnapshotMode::Fresh,
    )
}

/// Session-mode lane-controls apply for the params popup (see module docs).
pub(crate) fn set_lane_controls_session(
    app: &mut App,
    pattern_id: PatternId,
    step: usize,
    lane: Lane,
    tone: OverrideField<ToneId>,
    volume: OverrideField<u8>,
    gate: OverrideField<u8>,
) -> Result<OperationOutput, OperationError> {
    apply_lane_controls(
        app,
        pattern_id,
        step,
        lane,
        LaneControlFields { tone, volume, gate },
        SnapshotMode::Session,
    )
}

fn apply_lane_controls(
    app: &mut App,
    pattern_id: PatternId,
    step: usize,
    lane: Lane,
    fields: LaneControlFields,
    mode: SnapshotMode,
) -> Result<OperationOutput, OperationError> {
    let LaneControlFields { tone, volume, gate } = fields;
    validate_step_index(step)?;
    if let OverrideField::Set(value) = volume
        && !(1..=7).contains(&value)
    {
        return Err(validation_failed(format!(
            "volume {value} is out of range 1..=7"
        )));
    }
    if let OverrideField::Set(value) = gate
        && !(1..=16).contains(&value)
    {
        return Err(validation_failed(format!(
            "gate {value} is out of range 1..=16"
        )));
    }
    if let OverrideField::Set(tone_id) = tone
        && open_song(app)?.libraries.tone(tone_id).is_none()
    {
        return Err(OperationError::NotFound {
            resource: format!("tone {tone_id}"),
        });
    }
    let name = pattern_name(app, pattern_id)?;
    let cell = *pattern(open_song(app)?, pattern_id)?.steps[step].lane(lane);
    let (next_tone, next_volume, next_gate) = (
        apply_field(cell.tone, tone),
        apply_field(cell.volume, volume),
        apply_field(cell.gate, gate),
    );
    let changed = (next_tone, next_volume, next_gate) != (cell.tone, cell.volume, cell.gate);
    if mode == SnapshotMode::Fresh && !changed {
        return Ok(OperationOutput::LaneControlsUpdated {
            pattern_id,
            name,
            step,
            lane,
            tone: next_tone,
            volume: next_volume,
            gate: next_gate,
            changed: false,
        });
    }
    if mode == SnapshotMode::Fresh {
        app.push_undo();
    }
    let cell = pattern_mut(app, pattern_id)?.steps[step].lane_mut(lane);
    cell.tone = next_tone;
    cell.volume = next_volume;
    cell.gate = next_gate;
    app.mark_edited();
    Ok(OperationOutput::LaneControlsUpdated {
        pattern_id,
        name,
        step,
        lane,
        tone: next_tone,
        volume: next_volume,
        gate: next_gate,
        changed,
    })
}
