//! Payload parsing for the library and generator operations

use serde_json::Value;

use crate::model::chord::{ChordEntry, ChordMask, Role};
use crate::model::drum::DrumRow;
use crate::model::layout::Layout;
use crate::model::rhythm::RhythmCell;
use crate::model::tone::Wave;
use crate::ui::operations::{
    InstrumentFields, LibraryKind, OperationRequest, PresetFields, ToneFields,
};

use super::dispatch::ApiRejection;
use super::fields::{
    chord_mask, optional_bool, optional_string, optional_usize, require_object, required_string,
    required_u8, required_usize, unsigned_value,
};

fn id(object: &serde_json::Map<String, Value>) -> Result<u32, ApiRejection> {
    let value = match object.get("id") {
        Some(value) => unsigned_value(value, "id")?,
        None => {
            return Err(ApiRejection::validation_failed(
                "id is required (unsigned integer)",
            ));
        }
    };
    u32::try_from(value).map_err(|_| ApiRejection::validation_failed("id is out of range"))
}

fn kind(object: &serde_json::Map<String, Value>) -> Result<LibraryKind, ApiRejection> {
    match required_string(object, "kind")?.as_str() {
        "presets" => Ok(LibraryKind::Presets),
        "chords" => Ok(LibraryKind::Chords),
        "bass" => Ok(LibraryKind::Bass),
        "drums" => Ok(LibraryKind::Drums),
        "rhythms" => Ok(LibraryKind::Rhythms),
        "tones" => Ok(LibraryKind::Tones),
        "instruments" => Ok(LibraryKind::Instruments),
        other => Err(ApiRejection::validation_failed(format!(
            "kind must be one of presets, chords, bass, drums, rhythms, tones, instruments, got \"{other}\""
        ))),
    }
}

fn optional_u16(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<Option<u16>, ApiRejection> {
    match optional_usize(object, field)? {
        None => Ok(None),
        Some(value) => u16::try_from(value)
            .map(Some)
            .map_err(|_| ApiRejection::validation_failed(format!("{field} must be in 0..=65535"))),
    }
}

fn wave(object: &serde_json::Map<String, Value>) -> Result<Option<Wave>, ApiRejection> {
    match object.get("wave") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Wave::parse(text).map(Some).ok_or_else(|| {
            ApiRejection::validation_failed(format!(
                "wave must be one of \"P\", \"S\", \"T\", \"N\", got \"{text}\""
            ))
        }),
        Some(_) => Err(ApiRejection::validation_failed("wave must be a string")),
    }
}

fn layout_optional(
    object: &serde_json::Map<String, Value>,
) -> Result<Option<Layout>, ApiRejection> {
    match object.get("layout") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => {
            let layout: Layout = serde_json::from_value(value.clone()).map_err(|error| {
                ApiRejection::validation_failed(format!("layout is invalid: {error}"))
            })?;
            Ok(Some(layout))
        }
    }
}

fn cell(object: &serde_json::Map<String, Value>) -> Result<Option<u8>, ApiRejection> {
    match object.get("value") {
        None => Err(ApiRejection::validation_failed("value is required")),
        Some(Value::Null) => Ok(None),
        Some(value @ Value::Number(_)) => {
            let value = unsigned_value(value, "value")?;
            u8::try_from(value)
                .map(Some)
                .map_err(|_| ApiRejection::validation_failed("value must be in 0..=255"))
        }
        Some(_) => Err(ApiRejection::validation_failed(
            "value must be null or an unsigned integer",
        )),
    }
}

fn drum_row(object: &serde_json::Map<String, Value>, field: &str) -> Result<DrumRow, ApiRejection> {
    let invalid = || {
        ApiRejection::validation_failed(format!(
            "{field} must be an array of 16 cells (null or a drum key)"
        ))
    };
    let Value::Array(items) = object.get(field).cloned().unwrap_or(Value::Null) else {
        return Err(invalid());
    };
    if items.len() != 16 {
        return Err(invalid());
    }
    let mut row = [None; 16];
    for (index, item) in items.iter().enumerate() {
        row[index] = match item {
            Value::Null => None,
            Value::Number(_) => Some(
                u8::try_from(unsigned_value(item, field)?)
                    .map_err(|_| ApiRejection::validation_failed("drum key must be in 0..=255"))?,
            ),
            _ => return Err(invalid()),
        };
    }
    Ok(row)
}

fn role(object: &serde_json::Map<String, Value>) -> Result<Role, ApiRejection> {
    match required_string(object, "role")?.as_str() {
        "0" => Ok(Role::Unused),
        "1" => Ok(Role::Required),
        "2" => Ok(Role::Root),
        "3" => Ok(Role::Tone),
        "9" => Ok(Role::Extension),
        other => Err(ApiRejection::validation_failed(format!(
            "role must be one of \"0\", \"1\", \"2\", \"3\", \"9\", got \"{other}\""
        ))),
    }
}

fn rhythm_cell(object: &serde_json::Map<String, Value>) -> Result<RhythmCell, ApiRejection> {
    match object.get("cell") {
        Some(value) => serde_json::from_value(value.clone())
            .map_err(|error| ApiRejection::validation_failed(format!("cell is invalid: {error}"))),
        None => Err(ApiRejection::validation_failed("cell is required")),
    }
}

fn notes(object: &serde_json::Map<String, Value>) -> Result<Option<Vec<u8>>, ApiRejection> {
    match object.get("notes") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) => {
            let mut values = Vec::with_capacity(items.len());
            for item in items {
                let value = unsigned_value(item, "notes")?;
                values
                    .push(u8::try_from(value).map_err(|_| {
                        ApiRejection::validation_failed("notes must be in 0..=255")
                    })?);
            }
            Ok(Some(values))
        }
        Some(_) => Err(ApiRejection::validation_failed(
            "notes must be an array of unsigned integers",
        )),
    }
}

/// Parse one library/generator operation payload, or `None` when the
/// operation belongs to an older family.
pub(super) fn parse_library_operation(
    operation: &str,
    body: &Value,
) -> Option<Result<OperationRequest, ApiRejection>> {
    let result = match operation {
        "get_library" | "get_song_generator" | "get_song_duration" | "analyze_song"
        | "reset_library" => parse_object(body, operation, |_object| {
            Ok(match operation {
                "get_library" => OperationRequest::GetLibrary,
                "get_song_generator" => OperationRequest::GetSongGenerator,
                "get_song_duration" => OperationRequest::GetSongDuration,
                "analyze_song" => OperationRequest::AnalyzeSong,
                _ => OperationRequest::ResetLibrary,
            })
        }),
        "add_library_item" => parse_object(body, operation, |object| {
            Ok(OperationRequest::AddLibraryItem {
                kind: kind(object)?,
            })
        }),
        "copy_library_item" | "delete_library_item" => parse_object(body, operation, |object| {
            let kind = kind(object)?;
            let id = id(object)?;
            Ok(if operation == "copy_library_item" {
                OperationRequest::CopyLibraryItem { kind, id }
            } else {
                OperationRequest::DeleteLibraryItem { kind, id }
            })
        }),
        "move_library_item" => parse_object(body, operation, |object| {
            Ok(OperationRequest::MoveLibraryItem {
                kind: kind(object)?,
                id: id(object)?,
                to_index: required_usize(object, "to_index")?,
            })
        }),
        "rename_library_item" => parse_object(body, operation, |object| {
            Ok(OperationRequest::RenameLibraryItem {
                kind: kind(object)?,
                id: id(object)?,
                name: required_string(object, "name")?,
            })
        }),
        "update_preset" => parse_object(body, operation, |object| {
            Ok(OperationRequest::UpdatePreset {
                id: id(object)?,
                fields: PresetFields {
                    speed: optional_u16(object, "speed")?,
                    chord: optional_u32(object, "chord")?,
                    bass: optional_u32(object, "bass")?,
                    bass_quantize: match object.get("bass_quantize") {
                        None | Some(Value::Null) => None,
                        Some(_) => Some(required_u8(object, "bass_quantize")?),
                    },
                    drums: optional_u32(object, "drums")?,
                    melo_tone: optional_u32(object, "melo_tone")?,
                    sub_tone: optional_u32(object, "sub_tone")?,
                    melo_lowest_note: match object.get("melo_lowest_note") {
                        None | Some(Value::Null) => None,
                        Some(_) => Some(required_u8(object, "melo_lowest_note")?),
                    },
                    melo_density: match object.get("melo_density") {
                        None | Some(Value::Null) => None,
                        Some(_) => Some(required_u8(object, "melo_density")?),
                    },
                    melo_use16: match object.get("melo_use16") {
                        None | Some(Value::Null) => None,
                        Some(Value::Bool(value)) => Some(*value),
                        Some(_) => {
                            return Err(ApiRejection::validation_failed(
                                "melo_use16 must be a boolean",
                            ));
                        }
                    },
                    layout: layout_optional(object)?,
                },
            })
        }),
        "update_tone" => parse_object(body, operation, |object| {
            Ok(OperationRequest::UpdateTone {
                id: id(object)?,
                fields: ToneFields {
                    name: optional_string(object, "name")?,
                    wave: wave(object)?,
                    attack: optional_u8_in(object, "attack")?,
                    decay: optional_u8_in(object, "decay")?,
                    sustain: optional_u8_in(object, "sustain")?,
                    release: optional_u8_in(object, "release")?,
                    vibrato: optional_u8_in(object, "vibrato")?,
                },
            })
        }),
        "update_instrument" => parse_object(body, operation, |object| {
            Ok(OperationRequest::UpdateInstrument {
                id: id(object)?,
                fields: InstrumentFields {
                    key: optional_u8_in(object, "key")?,
                    abbr: optional_string(object, "abbr")?,
                    name: optional_string(object, "name")?,
                    wave: wave(object)?,
                    notes: notes(object)?,
                    decay: optional_u8_in(object, "decay")?,
                    sustain: optional_u8_in(object, "sustain")?,
                    velocity: optional_u8_in(object, "velocity")?,
                },
            })
        }),
        "set_bass_cell" | "set_drum_cell" => parse_object(body, operation, |object| {
            let id = id(object)?;
            let final_row = optional_bool(object, "final_row")?;
            let column = required_usize(object, "column")?;
            let value = cell(object)?;
            Ok(if operation == "set_bass_cell" {
                OperationRequest::SetBassCell {
                    id,
                    final_row,
                    column,
                    value,
                }
            } else {
                OperationRequest::SetDrumCell {
                    id,
                    final_row,
                    column,
                    value,
                }
            })
        }),
        "copy_bass_basic_to_final" => parse_object(body, operation, |object| {
            Ok(OperationRequest::CopyBassBasicToFinal { id: id(object)? })
        }),
        "set_drum_rows" => parse_object(body, operation, |object| {
            Ok(OperationRequest::SetDrumRows {
                id: id(object)?,
                basic: drum_row(object, "basic")?,
                final_row: drum_row(object, "final")?,
            })
        }),
        "set_rhythm_cell" => parse_object(body, operation, |object| {
            Ok(OperationRequest::SetRhythmCell {
                id: id(object)?,
                column: required_usize(object, "column")?,
                cell: rhythm_cell(object)?,
            })
        }),
        "set_chord_bars" => parse_object(body, operation, |object| {
            Ok(OperationRequest::SetChordBars {
                id: id(object)?,
                bars: required_u16(object, "bars")?,
            })
        }),
        "create_chord_progression" => parse_object(body, operation, |object| {
            Ok(OperationRequest::CreateChordProgression {
                name: required_string(object, "name")?,
                bars: required_u16(object, "bars")?,
                entries: chord_progression_entries(object)?,
            })
        }),
        "add_chord_entry" => parse_object(body, operation, |object| {
            Ok(OperationRequest::AddChordEntry {
                id: id(object)?,
                at_index: required_usize(object, "at_index")?,
            })
        }),
        "delete_chord_entry" | "toggle_chord_entry_kind" => {
            parse_object(body, operation, |object| {
                let id = id(object)?;
                let index = required_usize(object, "index")?;
                Ok(if operation == "delete_chord_entry" {
                    OperationRequest::DeleteChordEntry { id, index }
                } else {
                    OperationRequest::ToggleChordEntryKind { id, index }
                })
            })
        }
        "set_chord_entry_loc" => parse_object(body, operation, |object| {
            Ok(OperationRequest::SetChordEntryLoc {
                id: id(object)?,
                index: required_usize(object, "index")?,
                loc: required_u16(object, "loc")?,
            })
        }),
        "set_chord_entry_repeat" => parse_object(body, operation, |object| {
            Ok(OperationRequest::SetChordEntryRepeat {
                id: id(object)?,
                index: required_usize(object, "index")?,
                target: required_usize(object, "target")?,
            })
        }),
        "set_chord_entry_role" => parse_object(body, operation, |object| {
            Ok(OperationRequest::SetChordEntryRole {
                id: id(object)?,
                index: required_usize(object, "index")?,
                cell: required_usize(object, "cell")?,
                role: role(object)?,
            })
        }),
        "set_chord_entry_mask" => parse_object(body, operation, |object| {
            Ok(OperationRequest::SetChordEntryMask {
                id: id(object)?,
                index: required_usize(object, "index")?,
                notes: chord_mask(object)?,
            })
        }),
        _ => return None,
    };
    Some(result)
}

fn chord_progression_entries(
    object: &serde_json::Map<String, Value>,
) -> Result<Vec<ChordEntry>, ApiRejection> {
    let items = match object.get("entries") {
        Some(Value::Array(items)) => items,
        Some(_) => return Err(ApiRejection::validation_failed("entries must be an array")),
        None => {
            return Err(ApiRejection::validation_failed(
                "entries is required (array)",
            ));
        }
    };
    items
        .iter()
        .enumerate()
        .map(|(index, item)| chord_progression_entry(index, item))
        .collect()
}

fn chord_progression_entry(index: usize, value: &Value) -> Result<ChordEntry, ApiRejection> {
    let Value::Object(entry) = value else {
        return Err(ApiRejection::validation_failed(format!(
            "entry {index} must be an object"
        )));
    };
    let loc = match entry.get("loc") {
        Some(value) => {
            let value = unsigned_value(value, "loc")?;
            u16::try_from(value).map_err(|_| {
                ApiRejection::validation_failed(format!("entry {index}: loc must be in 0..=65535"))
            })?
        }
        None => {
            return Err(ApiRejection::validation_failed(format!(
                "entry {index}: loc is required (unsigned integer)"
            )));
        }
    };
    let notes = entry.get("notes");
    let repeat = entry.get("repeat");
    match (notes, repeat) {
        (None, None) => Err(ApiRejection::validation_failed(format!(
            "entry {index}: exactly one of notes or repeat is required"
        ))),
        (Some(_), Some(_)) => Err(ApiRejection::validation_failed(format!(
            "entry {index}: notes and repeat cannot both be present"
        ))),
        (Some(Value::String(text)), None) => {
            let mask = ChordMask::parse(text).map_err(|error| {
                ApiRejection::validation_failed(format!(
                    "entry {index}: notes is not a chord mask: {error}"
                ))
            })?;
            Ok(ChordEntry::notes(loc, mask, None))
        }
        (Some(Value::Null), None) => Err(ApiRejection::validation_failed(format!(
            "entry {index}: notes must not be null"
        ))),
        (Some(_), None) => Err(ApiRejection::validation_failed(format!(
            "entry {index}: notes must be a 12-cell chord mask string"
        ))),
        (None, Some(Value::Null)) => Err(ApiRejection::validation_failed(format!(
            "entry {index}: repeat must not be null"
        ))),
        (None, Some(value)) => {
            let value = unsigned_value(value, "repeat")?;
            let target = usize::try_from(value).map_err(|_| {
                ApiRejection::validation_failed(format!("entry {index}: repeat is too large"))
            })?;
            Ok(ChordEntry::repeat(loc, target))
        }
    }
}

fn optional_u8_in(
    object: &serde_json::Map<String, Value>,
    field: &str,
) -> Result<Option<u8>, ApiRejection> {
    match object.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => required_u8(object, field).map(Some),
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
