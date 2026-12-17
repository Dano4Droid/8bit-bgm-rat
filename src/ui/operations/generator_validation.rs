//! Shared generator validation: the range rules every generator block
//! must satisfy, enforced identically by the generation operations
//! here and the coming partial-update operation, so the rules cannot
//! drift between them.

use crate::model::library::Library;
use crate::model::note::{SONG_SPEEDS, STEP_DENOMINATORS};
use crate::model::song::GeneratorParams;

use super::support::validation_failed;
use super::types::{GeneratorUpdateFields, OperationError};

/// The range rules the model enforces on every saved generator block:
/// tempo, meter, step, quantize, final bars, melody fields, transpose
/// and layout, plus the preset shortcut resolving in the library.
/// The form only ever produces legal values, but API callers must not
/// be able to commit a block the next save would refuse.
pub(super) fn validate_params(
    params: &GeneratorParams,
    library: &Library,
) -> Result<(), OperationError> {
    validate_timing_values(params.speed, params.meter, params.step)?;
    if !(12..=15).contains(&params.bass_quantize) {
        return Err(validation_failed("bass_quantize must be in 12..=15"));
    }
    if params.bass_final_bar > crate::model::song::BARS_MAX {
        return Err(validation_failed(format!(
            "bass_final_bar must be in 0..={}",
            crate::model::song::BARS_MAX
        )));
    }
    if params.drums_final_bar > crate::model::song::BARS_MAX {
        return Err(validation_failed(format!(
            "drums_final_bar must be in 0..={}",
            crate::model::song::BARS_MAX
        )));
    }
    if !(28..=33).contains(&params.melo_lowest_note) {
        return Err(validation_failed("melo_lowest_note must be in 28..=33"));
    }
    if ![0, 2, 4].contains(&params.melo_density) {
        return Err(validation_failed("melo_density must be one of 0, 2, 4"));
    }
    if !(-5..=6).contains(&params.transpose) {
        return Err(validation_failed("transpose must be in -5..=6"));
    }
    if let Err(error) = params.layout.validate() {
        return Err(validation_failed(error.to_string()));
    }
    if let Some(preset) = params.preset
        && library.preset(preset).is_none()
    {
        return Err(validation_failed(format!(
            "generator preset {preset} does not exist in the library"
        )));
    }
    Ok(())
}

pub(super) fn validate_timing_values(
    speed: u16,
    meter: crate::model::step::Meter,
    step: u8,
) -> Result<(), OperationError> {
    if !SONG_SPEEDS.contains(&speed) {
        return Err(validation_failed(
            "speed must be one of 360, 312, 276, 240, 216, 192, 168, 156",
        ));
    }
    if !meter.is_valid() {
        return Err(validation_failed(format!(
            "meter {}/{} is not an allowed meter",
            meter.num, meter.den
        )));
    }
    if !STEP_DENOMINATORS.contains(&step) {
        return Err(validation_failed(format!(
            "step denominator {step} is not an allowed step note"
        )));
    }
    Ok(())
}

/// The whole-song bar count rule. The shared range rules operate on
/// parameters that carry neither `bars` nor `seed`, so the partial
/// update checks `bars` here against the merged generator block.
pub(super) fn validate_bars(bars: u16) -> Result<(), OperationError> {
    if !(1..=crate::model::song::BARS_MAX).contains(&bars) {
        return Err(validation_failed(format!(
            "bars must be in 1..={}",
            crate::model::song::BARS_MAX
        )));
    }
    Ok(())
}

/// The library-id existence check for a partial generator update:
/// every id the payload names (chord, bass, drums, melo/sub tones)
/// must exist in the library. Update path only — generation keeps
/// its current rejection behaviour and never calls this.
pub(super) fn validate_library_ids(
    fields: &GeneratorUpdateFields,
    library: &Library,
) -> Result<(), OperationError> {
    for (field, value, present) in [
        (
            "chord",
            fields.chord,
            fields.chord.map(|value| library.chord(value).is_some()),
        ),
        (
            "bass",
            fields.bass,
            fields.bass.map(|value| library.bass(value).is_some()),
        ),
        (
            "drums",
            fields.drums,
            fields.drums.map(|value| library.drums(value).is_some()),
        ),
        (
            "melo_tone",
            fields.melo_tone,
            fields.melo_tone.map(|value| library.tone(value).is_some()),
        ),
        (
            "sub_tone",
            fields.sub_tone,
            fields.sub_tone.map(|value| library.tone(value).is_some()),
        ),
    ] {
        if present == Some(false) {
            return Err(validation_failed(format!(
                "generator {field} {} does not exist in the library",
                value.unwrap_or_default()
            )));
        }
    }
    Ok(())
}
