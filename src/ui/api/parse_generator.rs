//! Payload parsing for the generator operations (ticket 06), split
//! from [`super::parse_library`] to keep both files within the size
//! ceiling.

use serde_json::Value;

use crate::generator::Timing;
use crate::model::layout::Layout;
use crate::model::song::{GeneratorParams, SongGenerator};
use crate::model::step::Meter;
use crate::ui::operations::{GeneratorUpdateFields, OperationRequest};

use super::dispatch::ApiRejection;
use super::fields::{
    meter_value, optional_i8, optional_present_bool, optional_u8, optional_u16, optional_u64,
    optional_usize, override_field, pattern_id, require_object, required_i32, required_u8,
    required_usize, unsigned_value,
};

fn optional_u32(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<Option<u32>, ApiRejection> {
    match object.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => {
            let value = unsigned_value(value, field)?;
            u32::try_from(value)
                .map(Some)
                .map_err(|_| ApiRejection::validation_failed(format!("{field} is out of range")))
        }
    }
}
fn required_u16(object: &serde_json::Map<String, Value>, field: &str) -> Result<u16, ApiRejection> {
    let value = required_usize(object, field)?;
    u16::try_from(value)
        .map_err(|_| ApiRejection::validation_failed(format!("{field} must be in 0..=65535")))
}
fn timing(object: &serde_json::Map<String, Value>) -> Result<Timing, ApiRejection> {
    let Value::Object(map) = object.get("timing").cloned().unwrap_or(Value::Null) else {
        return Err(ApiRejection::validation_failed(
            "timing is required (object with speed, meter and step)",
        ));
    };
    let speed = required_u16(&map, "speed")?;
    let meter: Meter = match map.get("meter") {
        Some(value) => serde_json::from_value(value.clone()).map_err(|error| {
            ApiRejection::validation_failed(format!("meter is invalid: {error}"))
        })?,
        None => {
            return Err(ApiRejection::validation_failed(
                "timing.meter is required ({num, den})",
            ));
        }
    };
    Ok(Timing {
        speed,
        meter,
        step: required_u8(&map, "step")?,
    })
}

/// The optional `generate_song` block: absent or `null` means "resolve at
/// execution to the song's stored generator block"; a present block must
/// deserialize (the same rejection message as before it became optional).
fn generator(
    object: &serde_json::Map<String, Value>,
) -> Result<Option<SongGenerator>, ApiRejection> {
    match object.get("generator") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => serde_json::from_value(value.clone())
            .map(Some)
            .map_err(|error| {
                ApiRejection::validation_failed(format!("generator is invalid: {error}"))
            }),
    }
}

fn params(object: &serde_json::Map<String, Value>) -> Result<GeneratorParams, ApiRejection> {
    match object.get("params") {
        Some(value) => serde_json::from_value(value.clone()).map_err(|error| {
            ApiRejection::validation_failed(format!("params is invalid: {error}"))
        }),
        None => Err(ApiRejection::validation_failed(
            "params is required (the generator params block)",
        )),
    }
}

fn parse_object(
    body: &Value,
    operation: &str,
    parse: impl FnOnce(&serde_json::Map<String, Value>) -> Result<OperationRequest, ApiRejection>,
) -> Result<OperationRequest, ApiRejection> {
    let object = require_object(operation, body)?;
    parse(object)
}

/// Parse one generator operation payload, or `None` when the
/// operation belongs to another family.
pub(super) fn parse_generator_operation(
    operation: &str,
    body: &Value,
) -> Option<Result<OperationRequest, ApiRejection>> {
    let result = match operation {
        "generate_song" => parse_object(body, operation, |object| {
            Ok(OperationRequest::GenerateSong {
                generator: generator(object)?,
                flags: super::fields::confirm_flags(object)?,
            })
        }),
        "generate_pattern" => parse_object(body, operation, |object| {
            let seed = match object.get("seed") {
                Some(value) => unsigned_value(value, "seed")?,
                None => {
                    return Err(ApiRejection::validation_failed(
                        "seed is required (unsigned integer)",
                    ));
                }
            };
            Ok(OperationRequest::GeneratePattern {
                seed,
                pattern_chord: optional_u32(object, "pattern_chord")?
                    .ok_or_else(|| ApiRejection::validation_failed("pattern_chord is required"))?,
                pattern_entry: required_usize(object, "pattern_entry")?,
                params: params(object)?,
                timing: timing(object)?,
                pool_index: optional_usize(object, "pool_index")?,
                arrangement_slot: optional_usize(object, "arrangement_slot")?,
            })
        }),
        "regenerate_pattern" => parse_object(body, operation, |object| {
            let pattern_id = pattern_id(object)?;
            let payload = super::parse_regeneration::regen_payload(object)?;
            Ok(OperationRequest::RegeneratePattern {
                pattern_id,
                keep_seed: payload.keep_seed,
                seed: payload.seed,
                dry_run: payload.dry_run,
                overrides: payload.overrides,
                freeze: payload.freeze,
            })
        }),
        "regenerate_arrangement_slot" => parse_object(body, operation, |object| {
            let slot = required_usize(object, "slot")?;
            let payload = super::parse_regeneration::regen_payload(object)?;
            Ok(OperationRequest::RegenerateArrangementSlot {
                slot,
                keep_seed: payload.keep_seed,
                seed: payload.seed,
                dry_run: payload.dry_run,
                overrides: payload.overrides,
                freeze: payload.freeze,
            })
        }),
        "rebuild_pattern" => parse_object(body, operation, |object| {
            Ok(OperationRequest::RebuildPattern {
                pattern_id: pattern_id(object)?,
            })
        }),
        "commit_transpose" => parse_object(body, operation, |object| {
            let transpose = i8::try_from(required_i32(object, "transpose")?)
                .map_err(|_| ApiRejection::validation_failed("transpose must be in -5..=6"))?;
            let keep_notes = match object.get("keep_notes") {
                None | Some(Value::Null) => true,
                Some(Value::Bool(value)) => *value,
                Some(_) => {
                    return Err(ApiRejection::validation_failed(
                        "keep_notes must be a boolean",
                    ));
                }
            };
            let pattern_id = match object.get("pattern_id") {
                None | Some(Value::Null) => None,
                Some(value) => Some(unsigned_value(value, "pattern_id")?),
            };
            Ok(OperationRequest::CommitTranspose {
                transpose,
                keep_notes,
                pattern_id,
            })
        }),
        "update_generator" => parse_object(body, operation, |object| {
            Ok(OperationRequest::UpdateGenerator {
                fields: GeneratorUpdateFields {
                    preset: override_field(object, "preset", |value| {
                        let value = unsigned_value(value, "preset")?;
                        u32::try_from(value)
                            .map_err(|_| ApiRejection::validation_failed("preset is out of range"))
                    })?,
                    seed: optional_u64(object, "seed")?,
                    bars: optional_u16(object, "bars")?,
                    share_identical: optional_present_bool(object, "share_identical")?,
                    speed: optional_u16(object, "speed")?,
                    meter: match object.get("meter") {
                        None | Some(Value::Null) => None,
                        Some(value) => Some(meter_value(value)?),
                    },
                    step: optional_u8(object, "step")?,
                    chord: optional_u32(object, "chord")?,
                    bass: optional_u32(object, "bass")?,
                    bass_quantize: optional_u8(object, "bass_quantize")?,
                    bass_final_bar: optional_u16(object, "bass_final_bar")?,
                    drums: optional_u32(object, "drums")?,
                    drums_final_bar: optional_u16(object, "drums_final_bar")?,
                    melo_tone: optional_u32(object, "melo_tone")?,
                    sub_tone: optional_u32(object, "sub_tone")?,
                    melo_lowest_note: optional_u8(object, "melo_lowest_note")?,
                    melo_density: optional_u8(object, "melo_density")?,
                    melo_use16: optional_present_bool(object, "melo_use16")?,
                    transpose: optional_i8(object, "transpose")?,
                    layout: match object.get("layout") {
                        None | Some(Value::Null) => None,
                        Some(value) => {
                            let layout: Layout =
                                serde_json::from_value(value.clone()).map_err(|error| {
                                    ApiRejection::validation_failed(format!(
                                        "layout is invalid: {error}"
                                    ))
                                })?;
                            Some(layout)
                        }
                    },
                },
            })
        }),
        _ => return None,
    };
    Some(result)
}
