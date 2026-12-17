//! Parsing for `apply_ops`: every entry is validated — object shape, string
//! name, allowed class, inner payload — before any operation executes, and
//! failures carry the entry's 0-based index in the pinned message form.

use serde_json::Value;

use super::dispatch::ApiRejection;
use super::fields::require_object;
use crate::ui::operations::{OperationClass, OperationRequest};

/// Parse the `apply_ops` payload, or `None` for every other operation.
pub(super) fn parse_batch_operation(
    operation: &str,
    body: &Value,
) -> Option<Result<OperationRequest, ApiRejection>> {
    if operation != "apply_ops" {
        return None;
    }
    Some(parse_apply_ops(operation, body))
}

fn parse_apply_ops(operation: &str, body: &Value) -> Result<OperationRequest, ApiRejection> {
    let object = require_object(operation, body)?;
    let items = match object.get("ops") {
        Some(Value::Array(items)) => items,
        Some(_) => return Err(ApiRejection::validation_failed("ops must be an array")),
        None => return Err(ApiRejection::validation_failed("ops is required (array)")),
    };
    if items.is_empty() {
        return Err(ApiRejection::validation_failed("ops must not be empty"));
    }
    let mut ops = Vec::with_capacity(items.len());
    for (index, entry) in items.iter().enumerate() {
        ops.push(parse_entry(index, entry)?);
    }
    Ok(OperationRequest::ApplyOps { ops })
}

fn parse_entry(index: usize, value: &Value) -> Result<OperationRequest, ApiRejection> {
    let Value::Object(entry) = value else {
        return Err(ApiRejection::validation_failed(format!(
            "op {index}: entry must be an object"
        )));
    };
    let name = match entry.get("op") {
        Some(Value::String(name)) => name.clone(),
        Some(_) => {
            return Err(ApiRejection::validation_failed(format!(
                "op {index}: op must be a string"
            )));
        }
        None => {
            return Err(ApiRejection::validation_failed(format!(
                "op {index}: op is required"
            )));
        }
    };
    if name == "apply_ops" {
        return Err(ApiRejection::validation_failed(format!(
            "op {index} ({name}): apply_ops cannot be nested"
        )));
    }
    if name == "undo" || name == "redo" {
        return Err(ApiRejection::validation_failed(format!(
            "op {index} ({name}): {name} cannot run inside apply_ops"
        )));
    }
    let payload = entry
        .get("payload")
        .cloned()
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()));
    // Inner payloads parse with the existing per-operation dispatch; its
    // reason is preserved under this entry's index and name.
    let request = super::parse::parse_operation(&name, &payload).map_err(|error| {
        ApiRejection::validation_failed(format!("op {index} ({name}): {}", error.message()))
    })?;
    let class = match request.classification() {
        OperationClass::DocumentMutation => return Ok(request),
        OperationClass::Read => "read",
        OperationClass::AppState => "app-state",
        OperationClass::FileOperation => "file",
    };
    Err(ApiRejection::validation_failed(format!(
        "op {index} ({name}): {class} operations are not allowed in apply_ops"
    )))
}
