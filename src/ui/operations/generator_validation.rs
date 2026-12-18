//! Shared model-backed validation for generator blocks, partial updates,
//! timing values and preset updates. Operations supply the validated surface
//! context and map model `ValidationError`s to `validation_failed`.

use crate::model::library::Library;
use crate::model::song::GeneratorParams;
use crate::model::step::Meter;
use crate::model::validation::{
    GeneratorRanges, ValidationError, check_bars, check_bass_quantize, check_density,
    check_generator_ranges, check_layout, check_lowest_note, check_meter, check_references,
    check_speed, check_step_denominator, check_transpose,
};

use super::support::validation_failed;
use super::types::{GeneratorUpdateFields, OperationError, PresetFields};

fn failed(error: ValidationError) -> OperationError {
    validation_failed(error.to_string())
}

/// Validate a whole generator block at the `generator` surface: range rules
/// and layout first, then the block's preset shortcut reference.
pub(super) fn validate_params(
    params: &GeneratorParams,
    library: &Library,
) -> Result<(), OperationError> {
    let context = "generator";
    check_generator_ranges(GeneratorRanges::from_params(context, params)).map_err(failed)?;
    validate_preset_reference(context, params.preset, library)
}

/// Check only the preset shortcut's existence, with the caller's context.
pub(super) fn validate_preset_reference(
    context: &str,
    preset: Option<u32>,
    library: &Library,
) -> Result<(), OperationError> {
    let Some(preset) = preset else {
        return Ok(());
    };
    check_references(
        context,
        [("preset", preset, library.preset(preset).is_some())],
    )
    .map_err(failed)
}

/// Validate the separate timing payload values at the `timing` surface.
pub(super) fn validate_timing_values(
    speed: u16,
    meter: Meter,
    step: u8,
) -> Result<(), OperationError> {
    let context = "timing";
    check_speed(context, speed).map_err(failed)?;
    check_meter(context, meter).map_err(failed)?;
    check_step_denominator(context, step).map_err(failed)
}

/// Validate the whole-song bar count at the `generator` surface.
pub(super) fn validate_bars(bars: u16) -> Result<(), OperationError> {
    check_bars("generator", bars).map_err(failed)
}

/// Validate a generator transpose at the `generator` surface.
pub(super) fn validate_transpose(transpose: i8) -> Result<(), OperationError> {
    check_transpose("generator", transpose).map_err(failed)
}

/// Check only the library ids present in a partial generator update, in
/// request order: chord, bass, drums, melo_tone, sub_tone.
pub(super) fn validate_requested_library_ids(
    fields: &GeneratorUpdateFields,
    library: &Library,
) -> Result<(), OperationError> {
    let references = [
        (
            "chord",
            fields.chord,
            fields.chord.is_some_and(|id| library.chord(id).is_some()),
        ),
        (
            "bass",
            fields.bass,
            fields.bass.is_some_and(|id| library.bass(id).is_some()),
        ),
        (
            "drums",
            fields.drums,
            fields.drums.is_some_and(|id| library.drums(id).is_some()),
        ),
        (
            "melo_tone",
            fields.melo_tone,
            fields
                .melo_tone
                .is_some_and(|id| library.tone(id).is_some()),
        ),
        (
            "sub_tone",
            fields.sub_tone,
            fields.sub_tone.is_some_and(|id| library.tone(id).is_some()),
        ),
    ];
    check_references(
        "generator",
        references
            .into_iter()
            .filter_map(|(kind, id, present)| id.map(|id| (kind, id, present))),
    )
    .map_err(failed)
}

/// Validate the ranges of a partial preset update at the `preset <id>` surface.
pub(super) fn validate_preset_fields(id: u32, fields: &PresetFields) -> Result<(), OperationError> {
    let context = format!("preset {id}");
    if let Some(speed) = fields.speed {
        check_speed(&context, speed).map_err(failed)?;
    }
    if let Some(value) = fields.bass_quantize {
        check_bass_quantize(&context, value).map_err(failed)?;
    }
    if let Some(value) = fields.melo_lowest_note {
        check_lowest_note(&context, value).map_err(failed)?;
    }
    if let Some(value) = fields.melo_density {
        check_density(&context, value).map_err(failed)?;
    }
    if let Some(layout) = fields.layout {
        check_layout(&context, layout).map_err(failed)?;
    }
    Ok(())
}

/// Check only the library ids present in a partial preset update, in request
/// order: chord, bass, drums, melo_tone, sub_tone.
pub(super) fn validate_preset_references(
    id: u32,
    fields: &PresetFields,
    library: &Library,
) -> Result<(), OperationError> {
    let context = format!("preset {id}");
    let references = [
        (
            "chord",
            fields.chord,
            fields.chord.is_some_and(|id| library.chord(id).is_some()),
        ),
        (
            "bass",
            fields.bass,
            fields.bass.is_some_and(|id| library.bass(id).is_some()),
        ),
        (
            "drums",
            fields.drums,
            fields.drums.is_some_and(|id| library.drums(id).is_some()),
        ),
        (
            "melo_tone",
            fields.melo_tone,
            fields
                .melo_tone
                .is_some_and(|id| library.tone(id).is_some()),
        ),
        (
            "sub_tone",
            fields.sub_tone,
            fields.sub_tone.is_some_and(|id| library.tone(id).is_some()),
        ),
    ];
    check_references(
        &context,
        references
            .into_iter()
            .filter_map(|(kind, id, present)| id.map(|id| (kind, id, present))),
    )
    .map_err(failed)
}
