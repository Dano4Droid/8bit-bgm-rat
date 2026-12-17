//! Operation payload parsing: one validated JSON object body per operation
//! name, mapped onto the shared [`OperationRequest`] values. Unknown
//! operation names and malformed payloads are rejections, never dispatches;
//! field-level range validation that needs the live song (tone existence,
//! drum instruments) stays in the operation layer.

use serde_json::Value;

use super::dispatch::ApiRejection;
use super::fields::*;
use crate::ui::operations::OperationRequest;

/// Parse one operation payload. `operation` is the URL segment; `body` is the
/// already-parsed JSON value (`null` for an absent/empty body).
pub fn parse_operation(operation: &str, body: &Value) -> Result<OperationRequest, ApiRejection> {
    if let Some(result) = super::parse_batch::parse_batch_operation(operation, body) {
        return result;
    }
    if let Some(result) = super::parse_generator::parse_generator_operation(operation, body) {
        return result;
    }
    if let Some(result) = super::parse_library::parse_library_operation(operation, body) {
        return result;
    }
    if let Some(result) = super::parse_app::parse_app_operation(operation, body) {
        return result;
    }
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
        "set_song_metadata" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::SetSongMetadata {
                title: optional_string(object, "title")?,
                author: optional_string(object, "author")?,
                notes: optional_string(object, "notes")?,
            })
        }
        "new_pattern" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::NewPattern {
                name: optional_string(object, "name")?,
            })
        }
        "copy_pattern" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::CopyPattern {
                pattern_id: pattern_id(object)?,
            })
        }
        "move_pattern" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::MovePattern {
                pattern_id: pattern_id(object)?,
                to_index: required_usize(object, "to_index")?,
            })
        }
        "toggle_regen_row" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::ToggleRegenRow {
                pattern_id: pattern_id(object)?,
                lane: regen_lane(object)?,
            })
        }
        "set_pattern_layout" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::SetPatternLayout {
                pattern_id: pattern_id(object)?,
                layout: layout_field(object)?,
            })
        }
        "set_chord_span" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::SetChordSpan {
                pattern_id: pattern_id(object)?,
                loc: required_u8(object, "loc")?,
                notes: chord_mask(object)?,
                base: optional_u8(object, "base")?,
            })
        }
        "delete_chord_span" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::DeleteChordSpan {
                pattern_id: pattern_id(object)?,
                loc: required_u8(object, "loc")?,
            })
        }
        "insert_arrangement_reference" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::InsertArrangementReference {
                pattern_id: pattern_id(object)?,
                slot: required_usize(object, "slot")?,
            })
        }
        "replace_arrangement_reference" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::ReplaceArrangementReference {
                pattern_id: pattern_id(object)?,
                slot: required_usize(object, "slot")?,
            })
        }
        "duplicate_arrangement_slot" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::DuplicateArrangementSlot {
                slot: required_usize(object, "slot")?,
            })
        }
        "duplicate_arrangement_slot_as_pattern" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::DuplicateArrangementSlotAsPattern {
                slot: required_usize(object, "slot")?,
            })
        }
        "remove_arrangement_slot" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::RemoveArrangementSlot {
                slot: required_usize(object, "slot")?,
            })
        }
        "move_arrangement_slot" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::MoveArrangementSlot {
                slot: required_usize(object, "slot")?,
                to: required_usize(object, "to")?,
            })
        }
        "set_play_range" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::SetPlayRange {
                play_start: optional_usize(object, "play_start")?,
                play_end: optional_usize(object, "play_end")?,
            })
        }
        "reset_play_range" => {
            require_object(operation, body)?;
            Ok(OperationRequest::ResetPlayRange)
        }
        "cycle_song_bpm" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::CycleSongBpm {
                delta: required_i32(object, "delta")?,
            })
        }
        "set_step_lane_note" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::SetStepLaneNote {
                pattern_id: pattern_id(object)?,
                step: required_usize(object, "step")?,
                lane: lane_field(object)?,
                note: note_field(object)?,
            })
        }
        "clear_step_lane" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::ClearStepLane {
                pattern_id: pattern_id(object)?,
                step: required_usize(object, "step")?,
                lane: lane_field(object)?,
            })
        }
        "clear_step_timing" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::ClearStepTiming {
                pattern_id: pattern_id(object)?,
                step: required_usize(object, "step")?,
            })
        }
        "delete_step_range" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::DeleteStepRange {
                pattern_id: pattern_id(object)?,
                start_step: required_usize(object, "start_step")?,
                end_step: required_usize(object, "end_step")?,
                lanes: lanes_field(object)?,
                include_timing: optional_bool(object, "include_timing")?,
            })
        }
        "transpose_step_range" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::TransposeStepRange {
                pattern_id: pattern_id(object)?,
                start_step: required_usize(object, "start_step")?,
                end_step: required_usize(object, "end_step")?,
                lanes: lanes_field(object)?,
                delta: required_i32(object, "delta")?,
            })
        }
        "set_step_timing" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::SetStepTiming {
                pattern_id: pattern_id(object)?,
                step: required_usize(object, "step")?,
                speed: override_field(object, "speed", |value| {
                    unsigned_value(value, "speed").and_then(|n| {
                        u16::try_from(n).map_err(|_| {
                            ApiRejection::validation_failed("speed must be in 0..=65535")
                        })
                    })
                })?,
                meter: override_field(object, "meter", meter_value)?,
                step_denominator: override_field(object, "step_denominator", |value| {
                    unsigned_value(value, "step_denominator").and_then(|n| {
                        u8::try_from(n).map_err(|_| {
                            ApiRejection::validation_failed("step_denominator must be in 0..=255")
                        })
                    })
                })?,
            })
        }
        "set_lane_controls" => {
            let object = require_object(operation, body)?;
            Ok(OperationRequest::SetLaneControls {
                pattern_id: pattern_id(object)?,
                step: required_usize(object, "step")?,
                lane: lane_field(object)?,
                tone: override_field(object, "tone", |value| {
                    unsigned_value(value, "tone").and_then(|n| {
                        u32::try_from(n)
                            .map_err(|_| ApiRejection::validation_failed("tone is out of range"))
                    })
                })?,
                volume: override_field(object, "volume", |value| {
                    unsigned_value(value, "volume").and_then(|n| {
                        u8::try_from(n).map_err(|_| {
                            ApiRejection::validation_failed("volume must be in 0..=255")
                        })
                    })
                })?,
                gate: override_field(object, "gate", |value| {
                    unsigned_value(value, "gate").and_then(|n| {
                        u8::try_from(n)
                            .map_err(|_| ApiRejection::validation_failed("gate must be in 0..=255"))
                    })
                })?,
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
