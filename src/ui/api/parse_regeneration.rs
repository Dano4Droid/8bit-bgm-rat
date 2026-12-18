//! Shared payload parsing for regeneration operations: the partial generator
//! settings/row override object and the freeze selector list. Both
//! `regenerate_pattern` and `regenerate_arrangement_slot` reuse this grammar.

use serde_json::Value;

use crate::generator::{FreezeToken, parse_freeze_value};
use crate::model::layout::Layout;
use crate::model::song::RowChoice;
use crate::model::validation::{
    ValidationError, check_bass_quantize, check_density, check_layout, check_lowest_note,
};
use crate::ui::operations::RegenOverrides;

use super::dispatch::ApiRejection;

const OVERRIDE_FIELDS: [&str; 12] = [
    "bass",
    "drums",
    "bass_quantize",
    "melo_tone",
    "sub_tone",
    "melo_lowest_note",
    "melo_density",
    "melo_use16",
    "transpose",
    "layout",
    "bass_row",
    "drums_row",
];

fn invalid(error: ValidationError) -> ApiRejection {
    ApiRejection::validation_failed(error.to_string())
}

fn non_null<'a>(key: &str, value: &'a Value) -> Result<&'a Value, ApiRejection> {
    if value.is_null() {
        return Err(ApiRejection::validation_failed(format!(
            "overrides.{key} must not be null"
        )));
    }
    Ok(value)
}

fn u32_field(key: &str, value: &Value) -> Result<u32, ApiRejection> {
    let value = non_null(key, value)?;
    let field = format!("overrides.{key}");
    let number = super::fields::unsigned_value(value, &field)?;
    u32::try_from(number)
        .map_err(|_| ApiRejection::validation_failed(format!("{field} is out of range")))
}

fn u8_field(key: &str, value: &Value) -> Result<u8, ApiRejection> {
    let value = non_null(key, value)?;
    let field = format!("overrides.{key}");
    let number = super::fields::unsigned_value(value, &field)?;
    u8::try_from(number)
        .map_err(|_| ApiRejection::validation_failed(format!("{field} is out of range")))
}

fn bool_field(key: &str, value: &Value) -> Result<bool, ApiRejection> {
    let value = non_null(key, value)?;
    match value {
        Value::Bool(flag) => Ok(*flag),
        _ => Err(ApiRejection::validation_failed(format!(
            "overrides.{key} must be a boolean"
        ))),
    }
}

fn transpose_field(value: &Value) -> Result<i8, ApiRejection> {
    let value = non_null("transpose", value)?;
    let number = match value {
        Value::Number(number) => number.as_i64().ok_or_else(|| {
            ApiRejection::validation_failed("overrides.transpose must be an integer")
        })?,
        _ => {
            return Err(ApiRejection::validation_failed(
                "overrides.transpose must be an integer",
            ));
        }
    };
    let transpose = i8::try_from(number)
        .map_err(|_| ApiRejection::validation_failed("overrides.transpose = out of range"))?;
    if !(-5..=6).contains(&transpose) {
        return Err(ApiRejection::validation_failed(format!(
            "overrides.transpose = {transpose} is not allowed (allowed: -5..=6)"
        )));
    }
    Ok(transpose)
}

fn row_field(key: &str, value: &Value) -> Result<RowChoice, ApiRejection> {
    let value = non_null(key, value)?;
    match value {
        Value::String(text) if text == "basic" => Ok(RowChoice::Basic),
        Value::String(text) if text == "final" => Ok(RowChoice::Final),
        _ => Err(ApiRejection::validation_failed(format!(
            "overrides.{key} must be \"basic\" or \"final\""
        ))),
    }
}

fn layout_field(value: &Value) -> Result<Layout, ApiRejection> {
    let value = non_null("layout", value)?;
    let Value::Object(map) = value else {
        return Err(ApiRejection::validation_failed(
            "overrides.layout must be an object with sub, drums and reverb booleans",
        ));
    };
    for key in map.keys() {
        if !["sub", "drums", "reverb"].contains(&key.as_str()) {
            return Err(ApiRejection::validation_failed(format!(
                "overrides.layout.{key} is not a supported layout field"
            )));
        }
    }
    let flag = |name: &str| -> Result<bool, ApiRejection> {
        match map.get(name) {
            Some(Value::Bool(flag)) => Ok(*flag),
            _ => Err(ApiRejection::validation_failed(format!(
                "overrides.layout.{name} is required (boolean)"
            ))),
        }
    };
    let layout = Layout {
        sub: flag("sub")?,
        drums: flag("drums")?,
        reverb: flag("reverb")?,
    };
    check_layout("overrides.layout", layout).map_err(invalid)?;
    Ok(layout)
}

/// Parse `overrides`: absent/null is no overrides; an object is a partial
/// overlay with no null fields. Unknown keys and out-of-range values reject
/// naming `overrides.<field>`.
pub(super) fn regen_overrides(
    object: &serde_json::Map<String, Value>,
) -> Result<Option<RegenOverrides>, ApiRejection> {
    let value = match object.get("overrides") {
        None | Some(Value::Null) => return Ok(None),
        Some(value) => value,
    };
    let Value::Object(map) = value else {
        return Err(ApiRejection::validation_failed(
            "overrides must be an object or null",
        ));
    };
    if map.is_empty() {
        return Ok(None);
    }
    let mut overrides = RegenOverrides::default();
    for (key, value) in map {
        if !OVERRIDE_FIELDS.contains(&key.as_str()) {
            return Err(ApiRejection::validation_failed(format!(
                "overrides.{key} is not a supported override field"
            )));
        }
        match key.as_str() {
            "bass" => overrides.bass = Some(u32_field(key, value)?),
            "drums" => overrides.drums = Some(u32_field(key, value)?),
            "bass_quantize" => {
                let value = u8_field(key, value)?;
                check_bass_quantize("overrides", value).map_err(invalid)?;
                overrides.bass_quantize = Some(value);
            }
            "melo_tone" => overrides.melo_tone = Some(u32_field(key, value)?),
            "sub_tone" => overrides.sub_tone = Some(u32_field(key, value)?),
            "melo_lowest_note" => {
                let value = u8_field(key, value)?;
                check_lowest_note("overrides", value).map_err(invalid)?;
                overrides.melo_lowest_note = Some(value);
            }
            "melo_density" => {
                let value = u8_field(key, value)?;
                check_density("overrides", value).map_err(invalid)?;
                overrides.melo_density = Some(value);
            }
            "melo_use16" => overrides.melo_use16 = Some(bool_field(key, value)?),
            "transpose" => overrides.transpose = Some(transpose_field(value)?),
            "layout" => overrides.layout = Some(layout_field(value)?),
            "bass_row" => overrides.bass_row = Some(row_field(key, value)?),
            "drums_row" => overrides.drums_row = Some(row_field(key, value)?),
            _ => unreachable!("allowed override key handled"),
        }
    }
    Ok(Some(overrides))
}

/// Parse `freeze`: absent/null is nothing frozen; any other value must be an
/// array of lane/timing names or integer channels 1-4. Channel-to-lane
/// duplicate rejection happens after resolution against the source pattern.
pub(super) fn regen_freeze(
    object: &serde_json::Map<String, Value>,
) -> Result<Vec<FreezeToken>, ApiRejection> {
    match object.get("freeze") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(value) => parse_freeze_value(value)
            .map_err(|error| ApiRejection::validation_failed(error.to_string())),
    }
}
