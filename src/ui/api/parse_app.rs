//! Payload parsing for the playback, settings, template and export
//! operations (ticket 07). Returns `None` when the operation belongs to
//! an older family. Field range rules that need live app state (octave
//! range, template existence) stay in the operation layer; the parse
//! layer only checks JSON types.

use serde_json::Value;

use super::dispatch::ApiRejection;
use super::fields::{confirm_flags, require_object, required_string, required_u8};
use crate::ui::operations::OperationRequest;

/// Parse one app-family operation payload.
pub(super) fn parse_app_operation(
    operation: &str,
    body: &Value,
) -> Option<Result<OperationRequest, ApiRejection>> {
    let result = match operation {
        "start_song_playback" => {
            require_object(operation, body).map(|_| OperationRequest::StartSongPlayback)
        }
        "start_tracker_playback" => {
            require_object(operation, body).map(|_| OperationRequest::StartTrackerPlayback)
        }
        "stop_playback" => require_object(operation, body).map(|_| OperationRequest::StopPlayback),
        "get_playback" => require_object(operation, body).map(|_| OperationRequest::GetPlayback),
        "set_song_looping" => require_object(operation, body).and_then(|object| {
            Ok(OperationRequest::SetSongLooping {
                looping: required_bool(object, "looping")?,
            })
        }),
        "get_settings" => require_object(operation, body).map(|_| OperationRequest::GetSettings),
        "set_input_octave" => require_object(operation, body).and_then(|object| {
            Ok(OperationRequest::SetInputOctave {
                input_octave: required_u8(object, "input_octave")?,
            })
        }),
        "list_templates" => {
            require_object(operation, body).map(|_| OperationRequest::ListTemplates)
        }
        "create_template" => require_object(operation, body).and_then(|object| {
            Ok(OperationRequest::CreateTemplate {
                name: required_string(object, "name")?,
                flags: confirm_flags(object)?,
            })
        }),
        "rename_template" => require_object(operation, body).and_then(|object| {
            Ok(OperationRequest::RenameTemplate {
                name: required_string(object, "name")?,
                new_name: required_string(object, "new_name")?,
                flags: confirm_flags(object)?,
            })
        }),
        "delete_template" => require_object(operation, body).and_then(|object| {
            Ok(OperationRequest::DeleteTemplate {
                name: required_string(object, "name")?,
                flags: confirm_flags(object)?,
            })
        }),
        "save_template_from_song" => require_object(operation, body).and_then(|object| {
            Ok(OperationRequest::SaveTemplateFromSong {
                name: required_string(object, "name")?,
                flags: confirm_flags(object)?,
            })
        }),
        "apply_template" => require_object(operation, body).and_then(|object| {
            Ok(OperationRequest::ApplyTemplate {
                name: required_string(object, "name")?,
            })
        }),
        "export_song" => require_object(operation, body).map(|_| OperationRequest::ExportSong),
        _ => return None,
    };
    Some(result)
}

/// A required boolean field; absent or null is a validation failure, never
/// a silent `false`.
fn required_bool(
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
