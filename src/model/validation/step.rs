//! Lane-object validation for one pattern step.

use super::super::library::Library;
use super::super::note::NOTE_MAX;
use super::super::step::{Lane, Step};
use super::{ValidationError, check_meter, check_step_denominator, check_step_speed};

/// Validate the lane objects of one step.
pub(crate) fn check_step(
    library: &Library,
    context: &str,
    step: &Step,
) -> Result<(), ValidationError> {
    if let Some(speed) = step.speed {
        check_step_speed(context, speed)?;
    }
    if let Some(meter) = step.meter {
        check_meter(context, meter)?;
    }
    if let Some(step_note) = step.step {
        check_step_denominator(context, step_note)?;
    }

    for lane in Lane::ALL {
        let lane_step = step.lane(lane);
        let lane_context = format!("{context}.{}", lane.name());
        if let Some(tone) = lane_step.tone
            && library.tone(tone).is_none()
        {
            return Err(ValidationError::MissingReference {
                context: lane_context,
                kind: "tone",
                id: tone,
            });
        }
        if let Some(volume) = lane_step.volume
            && !(1..=7).contains(&volume)
        {
            return Err(ValidationError::OutOfRange {
                context: lane_context,
                field: "volume",
                value: i64::from(volume),
                allowed: "1..=7",
            });
        }
        if let Some(gate) = lane_step.gate
            && !(1..=16).contains(&gate)
        {
            return Err(ValidationError::OutOfRange {
                context: lane_context,
                field: "gate",
                value: i64::from(gate),
                allowed: "1..=16",
            });
        }
        if let Some(key) = lane_step.note.drum_key()
            && library.instrument_by_key(key.get()).is_none()
        {
            return Err(ValidationError::MissingDrumKey {
                context: lane_context,
                key: key.get(),
            });
        }
        if let Some(pitch) = lane_step.note.pitch()
            && pitch > NOTE_MAX
        {
            return Err(ValidationError::OutOfRange {
                context: lane_context,
                field: "note",
                value: i64::from(pitch),
                allowed: "0..=59",
            });
        }
    }
    Ok(())
}
