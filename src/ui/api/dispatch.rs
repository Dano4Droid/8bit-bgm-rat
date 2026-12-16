//! JSON payloads <-> shared operations, and the response envelope.
//!
//! The server thread owns this half: it parses and validates a request body
//! into a typed [`OperationRequest`] (or rejects it with a structured
//! [`ApiRejection`] before dispatch) and serialises the operation's output
//! back into the `{"ok": true, "result": ...}` / `{"ok": false, "error":
//! {"code", "message"}}` envelope. Execution itself happens on the UI thread.

use serde_json::{Value, json};

use crate::ui::operations::{ConfirmFlags, OperationError, OperationOutput, OperationRequest};

/// A request rejected before (or instead of) reaching the operation layer,
/// carrying the envelope code and HTTP status it answers with.
#[derive(Debug)]
pub struct ApiRejection {
    status: u16,
    code: &'static str,
    message: String,
}

impl ApiRejection {
    fn new(status: u16, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }

    pub fn status(&self) -> u16 {
        self.status
    }

    pub fn code(&self) -> &'static str {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn unauthorized() -> Self {
        Self::new(401, "unauthorized", "missing or invalid bearer token")
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(403, "forbidden", message)
    }

    pub fn unknown_operation(operation: &str) -> Self {
        Self::new(
            404,
            "unknown_operation",
            format!("unknown operation \"{operation}\""),
        )
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(404, "not_found", message)
    }

    pub fn method_not_allowed() -> Self {
        Self::new(405, "method_not_allowed", "only POST is accepted")
    }

    pub fn payload_too_large() -> Self {
        Self::new(
            413,
            "payload_too_large",
            "request body exceeds the 1 MiB (1048576 bytes) cap",
        )
    }

    pub fn headers_too_large() -> Self {
        Self::new(431, "headers_too_large", "request headers exceed 16 KiB")
    }

    pub fn validation_failed(message: impl Into<String>) -> Self {
        Self::new(400, "validation_failed", message)
    }

    pub fn io_error(message: impl Into<String>) -> Self {
        Self::new(500, "io_error", message)
    }

    /// Map a shared-layer failure onto its envelope code and HTTP status.
    pub fn from_operation(error: &OperationError) -> Self {
        let (status, message) = match error {
            OperationError::ConfirmationNeeded { message } => (409, message.clone()),
            OperationError::NotFound { resource } => (404, format!("not found: {resource}")),
            OperationError::ValidationFailed { message } => (400, message.clone()),
            OperationError::Forbidden { message } => (403, message.clone()),
            OperationError::Io { message } => (500, message.clone()),
        };
        Self::new(status, error.code(), message)
    }
}

impl std::fmt::Display for ApiRejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ApiRejection {}

/// The success envelope body for one executed operation.
pub fn success_body(output: &OperationOutput) -> String {
    json!({ "ok": true, "result": result_json(output) }).to_string()
}

/// The structured-error envelope body for one rejection.
pub fn error_body(rejection: &ApiRejection) -> String {
    json!({
        "ok": false,
        "error": { "code": rejection.code(), "message": rejection.message() },
    })
    .to_string()
}

fn result_json(output: &OperationOutput) -> Value {
    match output {
        OperationOutput::SongList(rows) => json!({
            "songs": rows
                .iter()
                .map(|row| json!({
                    "name": row.name,
                    "title": row.title,
                    "bpm": row.bpm,
                    "bars": row.bars,
                    "patterns": row.patterns,
                    "modified_unix_seconds": row
                        .modified
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs()),
                }))
                .collect::<Vec<_>>(),
        }),
        OperationOutput::PatternRenamed {
            pattern_id,
            previous_name,
            name,
            changed,
        } => json!({
            "pattern_id": pattern_id,
            "previous_name": previous_name,
            "name": name,
            "changed": changed,
            "summary": output.summary(),
        }),
        OperationOutput::PatternDeleted {
            pattern_id,
            name,
            removed_slots,
        } => json!({
            "pattern_id": pattern_id,
            "name": name,
            "removed_slots": removed_slots,
            "summary": output.summary(),
        }),
        OperationOutput::SongCreated => json!({
            "filename": null,
            "summary": output.summary(),
        }),
        OperationOutput::SongOpened { name } => json!({
            "name": name,
            "filename": name,
            "summary": output.summary(),
        }),
        OperationOutput::SongSaved { name } => json!({
            "name": name,
            "filename": name,
            "summary": output.summary(),
        }),
        OperationOutput::SongSavedAs {
            previous_name,
            name,
        } => json!({
            "previous_name": previous_name,
            "name": name,
            "filename": name,
            "summary": output.summary(),
        }),
        OperationOutput::SongRenamed {
            previous_name,
            name,
            changed,
            was_open,
        } => json!({
            "previous_name": previous_name,
            "name": name,
            "changed": changed,
            "was_open": was_open,
            "summary": output.summary(),
        }),
        OperationOutput::SongDeleted { name, was_open } => json!({
            "name": name,
            "was_open": was_open,
            "summary": output.summary(),
        }),
    }
}

/// Parse one operation payload. `operation` is the URL segment; `body` is the
/// already-parsed JSON value (`null` for an absent/empty body). Unknown
/// operation names and malformed payloads are rejections, never dispatches.
pub fn parse_operation(operation: &str, body: &Value) -> Result<OperationRequest, ApiRejection> {
    match operation {
        "list_songs" => {
            require_object(operation, body)?;
            Ok(OperationRequest::ListSongs)
        }
        "rename_pattern" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::RenamePattern {
                pattern_id: pattern_id(object)?,
                name: required_string(object, "name")?,
            })
        }
        "delete_pattern" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::DeletePattern {
                pattern_id: pattern_id(object)?,
                flags: confirm_flags(object)?,
            })
        }
        "new_song" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::NewSong {
                flags: confirm_flags(object)?,
            })
        }
        "open_song" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::OpenSong {
                name: required_string(object, "name")?,
                flags: confirm_flags(object)?,
            })
        }
        "save_song" => {
            require_object(operation, body)?;
            Ok(OperationRequest::SaveSong)
        }
        "save_song_as" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::SaveSongAs {
                name: required_string(object, "name")?,
                flags: confirm_flags(object)?,
            })
        }
        "rename_song" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::RenameSong {
                name: required_string(object, "name")?,
                new_name: required_string(object, "new_name")?,
                flags: confirm_flags(object)?,
            })
        }
        "delete_song" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::DeleteSong {
                name: required_string(object, "name")?,
                flags: confirm_flags(object)?,
            })
        }
        other => Err(ApiRejection::unknown_operation(other)),
    }
}

fn require_object<'a>(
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

fn pattern_id(object: &serde_json::Map<String, Value>) -> Result<u64, ApiRejection> {
    match object.get("pattern_id") {
        Some(Value::Number(number)) => number.as_u64().ok_or_else(|| {
            ApiRejection::validation_failed("pattern_id must be an unsigned integer")
        }),
        Some(_) => Err(ApiRejection::validation_failed(
            "pattern_id must be an unsigned integer",
        )),
        None => Err(ApiRejection::validation_failed(
            "pattern_id is required (unsigned integer)",
        )),
    }
}

fn required_string(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<String, ApiRejection> {
    match object.get(field) {
        Some(Value::String(value)) => Ok(value.clone()),
        Some(_) => Err(ApiRejection::validation_failed(format!(
            "{field} must be a string"
        ))),
        None => Err(ApiRejection::validation_failed(format!(
            "{field} is required"
        ))),
    }
}

fn confirm_flags(object: &serde_json::Map<String, Value>) -> Result<ConfirmFlags, ApiRejection> {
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
