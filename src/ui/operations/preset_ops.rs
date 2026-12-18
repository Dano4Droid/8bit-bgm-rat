//! Preset field edits: fresh and session applies for the Presets page editor.

use super::super::app::App;
use super::library_ops::item_index;
use super::outputs::OperationOutput;
use super::support::{SnapshotMode, open_song, open_song_mut};
use super::types::{LibraryKind, OperationError, PresetFields};

/// Set preset fields (fresh mode).
pub(crate) fn update_preset(
    app: &mut App,
    id: u32,
    fields: PresetFields,
) -> Result<OperationOutput, OperationError> {
    apply_preset(app, id, fields, SnapshotMode::Fresh)
}

/// Preset session apply for the Presets page editor.
pub(crate) fn update_preset_session(
    app: &mut App,
    id: u32,
    fields: PresetFields,
) -> Result<OperationOutput, OperationError> {
    apply_preset(app, id, fields, SnapshotMode::Session)
}

fn apply_preset(
    app: &mut App,
    id: u32,
    fields: PresetFields,
    mode: SnapshotMode,
) -> Result<OperationOutput, OperationError> {
    super::generator_validation::validate_preset_fields(id, &fields)?;
    let song = open_song(app)?;
    let index = item_index(&song.libraries, LibraryKind::Presets, id)?;
    let library = &song.libraries;
    super::generator_validation::validate_preset_references(id, &fields, library)?;
    let current = library.presets[index].clone();
    let mut next = current.clone();
    if let Some(value) = fields.speed {
        next.speed = value;
    }
    if let Some(value) = fields.chord {
        next.chord = value;
    }
    if let Some(value) = fields.bass {
        next.bass = value;
    }
    if let Some(value) = fields.bass_quantize {
        next.bass_quantize = value;
    }
    if let Some(value) = fields.drums {
        next.drums = value;
    }
    if let Some(value) = fields.melo_tone {
        next.melo_tone = value;
    }
    if let Some(value) = fields.sub_tone {
        next.sub_tone = value;
    }
    if let Some(value) = fields.melo_lowest_note {
        next.melo_lowest_note = value;
    }
    if let Some(value) = fields.melo_density {
        next.melo_density = value;
    }
    if let Some(value) = fields.melo_use16 {
        next.melo_use16 = value;
    }
    if let Some(value) = fields.layout {
        next.layout = value;
    }
    let changed = next != current;
    if mode == SnapshotMode::Fresh && !changed {
        return Ok(OperationOutput::PresetUpdated {
            preset: current,
            changed: false,
        });
    }
    if mode == SnapshotMode::Fresh {
        app.push_undo();
    }
    open_song_mut(app)?.libraries.presets[index] = next.clone();
    app.mark_edited();
    Ok(OperationOutput::PresetUpdated {
        preset: next,
        changed,
    })
}
