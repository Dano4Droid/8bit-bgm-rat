//! Payload field decoders shared by every operation parser: strict about
//! types (a wrong-typed field is `validation_failed`, never a coercion),
//! tolerant about absent optional fields. Range rules that need the live
//! song stay in the operation layer.

use serde_json::Value;

use crate::model::chord::ChordMask;
use crate::model::layout::Layout;
use crate::model::note::LaneNote;
use crate::model::step::{Lane, Meter};
use crate::ui::operations::{ConfirmFlags, OperationRequest, OverrideField, RegenLane};

use super::dispatch::ApiRejection;

pub(super) fn require_object<'a>(
    operation: &str,
    body: &'a Value,
) -> Result<&'a serde_json::Map<String, Value>, ApiRejection> {
    match body {
        Value::Object(map) => Ok(map),
        _ => Err(ApiRejection::validation_failed(format!(
            "{operation} requires a JSON object body"
        ))),
    }
}

pub(super) fn parse_object(
    body: &Value,
    operation: &str,
    parse: impl FnOnce(&serde_json::Map<String, Value>) -> Result<OperationRequest, ApiRejection>,
) -> Result<OperationRequest, ApiRejection> {
    let object = require_object(operation, body)?;
    parse(object)
}

pub(super) fn pattern_id(object: &serde_json::Map<String, Value>) -> Result<u64, ApiRejection> {
    match object.get("pattern_id") {
        None => Err(ApiRejection::validation_failed(
            "pattern_id is required (unsigned integer)",
        )),
        Some(value) => unsigned_value(value, "pattern_id"),
    }
}

pub(super) fn required_string(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<String, ApiRejection> {
    let Some(value) = object.get(field) else {
        return Err(ApiRejection::validation_failed(format!(
            "{field} is required"
        )));
    };
    match value {
        Value::String(value) => Ok(value.clone()),
        _ => Err(ApiRejection::validation_failed(format!(
            "{field} must be a string"
        ))),
    }
}

pub(super) fn optional_string(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<Option<String>, ApiRejection> {
    match object.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(ApiRejection::validation_failed(format!(
            "{field} must be a string"
        ))),
    }
}

fn unsigned(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<Option<u64>, ApiRejection> {
    match object.get(field) {
        None => Ok(None),
        Some(value) => unsigned_value(value, field).map(Some),
    }
}

pub(super) fn unsigned_value(value: &Value, field: &str) -> Result<u64, ApiRejection> {
    match value {
        Value::Number(number) => number.as_u64().ok_or_else(|| {
            ApiRejection::validation_failed(format!("{field} must be an unsigned integer"))
        }),
        _ => Err(ApiRejection::validation_failed(format!(
            "{field} must be an unsigned integer"
        ))),
    }
}

pub(super) fn required_usize(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<usize, ApiRejection> {
    let value = unsigned(object, field)?.ok_or_else(|| {
        ApiRejection::validation_failed(format!("{field} is required (unsigned integer)"))
    })?;
    usize::try_from(value)
        .map_err(|_| ApiRejection::validation_failed(format!("{field} is too large")))
}

pub(super) fn optional_usize(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<Option<usize>, ApiRejection> {
    unsigned(object, field)?
        .map(|value| {
            usize::try_from(value)
                .map_err(|_| ApiRejection::validation_failed(format!("{field} is too large")))
        })
        .transpose()
}

pub(super) fn required_u8(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<u8, ApiRejection> {
    u8::try_from(required_usize(object, field)?)
        .map_err(|_| ApiRejection::validation_failed(format!("{field} must be in 0..=255")))
}

pub(super) fn required_u16(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<u16, ApiRejection> {
    u16::try_from(required_usize(object, field)?)
        .map_err(|_| ApiRejection::validation_failed(format!("{field} must be in 0..=65535")))
}

pub(super) fn optional_u8(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<Option<u8>, ApiRejection> {
    match object.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => optional_usize(object, field)?
            .map(u8::try_from)
            .transpose()
            .map_err(|_| ApiRejection::validation_failed(format!("{field} must be in 0..=255"))),
    }
}

pub(super) fn required_i32(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<i32, ApiRejection> {
    let value = match object.get(field) {
        Some(Value::Number(number)) => number.as_i64().ok_or_else(|| {
            ApiRejection::validation_failed(format!("{field} must be an integer"))
        })?,
        Some(_) => {
            return Err(ApiRejection::validation_failed(format!(
                "{field} must be an integer"
            )));
        }
        None => {
            return Err(ApiRejection::validation_failed(format!(
                "{field} is required (integer)"
            )));
        }
    };
    i32::try_from(value)
        .map_err(|_| ApiRejection::validation_failed(format!("{field} is out of range")))
}

pub(super) fn regen_lane(
    object: &serde_json::Map<String, Value>,
) -> Result<RegenLane, ApiRejection> {
    match required_string(object, "lane")?.as_str() {
        "bass" => Ok(RegenLane::Bass),
        "drums" => Ok(RegenLane::Drums),
        other => Err(ApiRejection::validation_failed(format!(
            "lane must be \"bass\" or \"drums\", got \"{other}\""
        ))),
    }
}

fn layout_value(value: &Value) -> Result<Layout, ApiRejection> {
    serde_json::from_value(value.clone())
        .map_err(|error| ApiRejection::validation_failed(format!("layout is invalid: {error}")))
}

/// Optional `layout` field: absent or `null` leaves it unchanged.
pub(super) fn layout_optional(
    object: &serde_json::Map<String, Value>,
) -> Result<Option<Layout>, ApiRejection> {
    match object.get("layout") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => layout_value(value).map(Some),
    }
}

/// Required `layout`: `null` clears it, an object sets it.
pub(super) fn layout_field(
    object: &serde_json::Map<String, Value>,
) -> Result<Option<Layout>, ApiRejection> {
    match object.get("layout") {
        None => Err(ApiRejection::validation_failed(
            "layout is required (object or null)",
        )),
        Some(Value::Null) => Ok(None),
        Some(value) => layout_value(value).map(Some),
    }
}

pub(super) fn chord_mask(
    object: &serde_json::Map<String, Value>,
) -> Result<ChordMask, ApiRejection> {
    let text = required_string(object, "notes")?;
    ChordMask::parse(&text).map_err(|error| {
        ApiRejection::validation_failed(format!("notes is not a chord mask: {error}"))
    })
}

/// One override field: absent = unchanged, `null` = clear, a value = set.
pub(super) fn override_field<T>(
    object: &serde_json::Map<String, Value>,
    field: &str,
    parse: impl Fn(&Value) -> Result<T, ApiRejection>,
) -> Result<OverrideField<T>, ApiRejection> {
    match object.get(field) {
        None => Ok(OverrideField::Unchanged),
        Some(Value::Null) => Ok(OverrideField::Clear),
        Some(value) => Ok(OverrideField::Set(parse(value)?)),
    }
}

/// Required boolean; absent or null is a validation failure.
pub(super) fn required_bool(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<bool, ApiRejection> {
    match object.get(field) {
        Some(Value::Bool(value)) => Ok(*value),
        _ => Err(ApiRejection::validation_failed(format!(
            "{field} must be a boolean"
        ))),
    }
}

pub(super) fn optional_bool(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<bool, ApiRejection> {
    match object.get(field) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(value)) => Ok(*value),
        Some(_) => Err(ApiRejection::validation_failed(format!(
            "{field} must be a boolean"
        ))),
    }
}

/// Optional unsigned: absent or `null` is `None`.
pub(super) fn optional_u64(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<Option<u64>, ApiRejection> {
    match object.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => Ok(Some(unsigned_value(value, field)?)),
    }
}

pub(super) fn optional_u16(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<Option<u16>, ApiRejection> {
    match optional_u64(object, field)? {
        None => Ok(None),
        Some(value) => u16::try_from(value)
            .map(Some)
            .map_err(|_| ApiRejection::validation_failed(format!("{field} must be in 0..=65535"))),
    }
}

pub(super) fn optional_u32(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<Option<u32>, ApiRejection> {
    match optional_u64(object, field)? {
        None => Ok(None),
        Some(value) => u32::try_from(value)
            .map(Some)
            .map_err(|_| ApiRejection::validation_failed(format!("{field} is out of range"))),
    }
}

pub(super) fn optional_i8(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<Option<i8>, ApiRejection> {
    match object.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => {
            let value = number.as_i64().ok_or_else(|| {
                ApiRejection::validation_failed(format!("{field} must be an integer"))
            })?;
            i8::try_from(value).map(Some).map_err(|_| {
                ApiRejection::validation_failed(format!("{field} must be in -128..=127"))
            })
        }
        Some(_) => Err(ApiRejection::validation_failed(format!(
            "{field} must be an integer"
        ))),
    }
}

/// Optional boolean where absent or `null` is `None`, unlike [`optional_bool`].
pub(super) fn optional_present_bool(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<Option<bool>, ApiRejection> {
    match object.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        Some(_) => Err(ApiRejection::validation_failed(format!(
            "{field} must be a boolean"
        ))),
    }
}

fn lane_from_name(name: &str) -> Result<Lane, ApiRejection> {
    match name {
        "melody" => Ok(Lane::Melody),
        "bass" => Ok(Lane::Bass),
        "sub" => Ok(Lane::Sub),
        "drums" => Ok(Lane::Drums),
        "reverb" => Ok(Lane::Reverb),
        other => Err(ApiRejection::validation_failed(format!(
            "lane must be one of melody, bass, sub, drums, reverb, got \"{other}\""
        ))),
    }
}

pub(super) fn lane_field(object: &serde_json::Map<String, Value>) -> Result<Lane, ApiRejection> {
    lane_from_name(&required_string(object, "lane")?)
}

pub(super) fn lanes_field(
    object: &serde_json::Map<String, Value>,
) -> Result<Vec<Lane>, ApiRejection> {
    match object.get("lanes") {
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::String(name) => lane_from_name(name),
                _ => Err(ApiRejection::validation_failed(
                    "lanes must be an array of lane name strings",
                )),
            })
            .collect(),
        Some(_) => Err(ApiRejection::validation_failed(
            "lanes must be an array of lane name strings",
        )),
        None => Err(ApiRejection::validation_failed("lanes is required")),
    }
}

/// The `note` field in the file format's spelling (`null`, `-1`, pitch, drum key).
pub(super) fn note_field(
    object: &serde_json::Map<String, Value>,
) -> Result<LaneNote, ApiRejection> {
    match object.get("note") {
        Some(value) => serde_json::from_value(value.clone())
            .map_err(|error| ApiRejection::validation_failed(format!("note is invalid: {error}"))),
        None => Err(ApiRejection::validation_failed("note is required")),
    }
}

/// The `meter` override value: a `{num, den}` object.
pub(super) fn meter_value(value: &Value) -> Result<Meter, ApiRejection> {
    serde_json::from_value(value.clone())
        .map_err(|error| ApiRejection::validation_failed(format!("meter is invalid: {error}")))
}

pub(super) fn confirm_flags(
    object: &serde_json::Map<String, Value>,
) -> Result<ConfirmFlags, ApiRejection> {
    let flag = |name: &str| -> Result<bool, ApiRejection> {
        match object.get(name) {
            Some(Value::Bool(value)) => Ok(*value),
            Some(_) => Err(ApiRejection::validation_failed(format!(
                "{name} must be a boolean"
            ))),
            None => Ok(false),
        }
    };
    Ok(ConfirmFlags {
        discard: flag("discard")?,
        overwrite: flag("overwrite")?,
        confirm: flag("confirm")?,
    })
}
