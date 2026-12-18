//! Library field edits: tone and instrument field updates, plus the
//! song generator block's partial update. Preset edits live in
//! [`super::preset_ops`]; grid writes live in [`super::library_cell_ops`].
//!
//! Fresh operations snapshot only when a field actually changes, like
//! the grid writes always did. The `*_session` applies serve the
//! Library page editors and the tracker tone editor, whose handlers
//! own the one-snapshot-per-session rule; they never push and mark
//! dirty on every write, exactly as those editors always did.

use crate::model::instrument::{INSTRUMENT_KEY_MAX, INSTRUMENT_KEY_MIN, INSTRUMENT_VELOCITY_MAX};
use crate::model::note::NOTE_MAX;
use crate::model::song::GeneratorParams;
use crate::model::tone::{TONE_SUSTAIN_MAX, TONE_TIME_MAX};

use super::super::app::App;
use super::super::library::references;
use super::library_ops::item_index;
use super::outputs::OperationOutput;
use super::support::validation_failed;
use super::support::{SnapshotMode, open_song, open_song_mut};
use super::types::{
    GeneratorUpdateFields, InstrumentFields, LibraryKind, OperationError, OverrideField,
    PresetFields, ToneFields,
};

/// Partially update the song generator block (fresh mode). Only the
/// fields present in `fields` change — `preset` above all is
/// triple-state and naming other fields never clears it. The whole
/// request is validated against the merged block (shared range rules
/// plus the update-only library-id check) before anything is
/// applied; a real change takes exactly one snapshot.
pub(crate) fn update_generator(
    app: &mut App,
    fields: GeneratorUpdateFields,
) -> Result<OperationOutput, OperationError> {
    let song = open_song(app)?;
    let current = song.generator.clone();
    let library = &song.libraries;
    super::generator_validation::validate_requested_library_ids(&fields, library)?;
    let mut next = current.clone();
    match fields.preset {
        OverrideField::Unchanged => {}
        OverrideField::Clear => next.preset = None,
        OverrideField::Set(preset) => next.preset = Some(preset),
    }
    if let Some(value) = fields.seed {
        next.seed = value;
    }
    if let Some(value) = fields.bars {
        next.bars = value;
    }
    if let Some(value) = fields.share_identical {
        next.share_identical = value;
    }
    if let Some(value) = fields.speed {
        next.speed = value;
    }
    if let Some(value) = fields.meter {
        next.meter = value;
    }
    if let Some(value) = fields.step {
        next.step = value;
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
    if let Some(value) = fields.bass_final_bar {
        next.bass_final_bar = value;
    }
    if let Some(value) = fields.drums {
        next.drums = value;
    }
    if let Some(value) = fields.drums_final_bar {
        next.drums_final_bar = value;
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
    if let Some(value) = fields.transpose {
        next.transpose = value;
    }
    if let Some(value) = fields.layout {
        next.layout = value;
    }
    super::generator_validation::validate_bars(next.bars)?;
    super::generator_validation::validate_params(&GeneratorParams::from(&next), library)?;
    let changed = next != current;
    if !changed {
        return Ok(OperationOutput::GeneratorUpdated {
            generator: current,
            changed: false,
        });
    }
    app.push_undo();
    open_song_mut(app)?.generator = next.clone();
    app.mark_edited();
    Ok(OperationOutput::GeneratorUpdated {
        generator: next,
        changed,
    })
}

/// Set tone fields (fresh mode).
pub(crate) fn update_tone(
    app: &mut App,
    id: u32,
    fields: ToneFields,
) -> Result<OperationOutput, OperationError> {
    apply_tone(app, id, fields, SnapshotMode::Fresh)
}

/// Tone session apply for the Tones page and the tracker tone editor.
pub(crate) fn update_tone_session(
    app: &mut App,
    id: u32,
    fields: ToneFields,
) -> Result<OperationOutput, OperationError> {
    apply_tone(app, id, fields, SnapshotMode::Session)
}

fn apply_tone(
    app: &mut App,
    id: u32,
    fields: ToneFields,
    mode: SnapshotMode,
) -> Result<OperationOutput, OperationError> {
    for (field, value, max) in [
        ("attack", fields.attack, TONE_TIME_MAX),
        ("decay", fields.decay, TONE_TIME_MAX),
        ("sustain", fields.sustain, TONE_SUSTAIN_MAX),
        ("release", fields.release, TONE_TIME_MAX),
        ("vibrato", fields.vibrato, TONE_TIME_MAX),
    ] {
        if let Some(value) = value
            && value > max
        {
            return Err(validation_failed(format!("{field} must be in 0..={max}")));
        }
    }
    let song = open_song(app)?;
    let index = item_index(&song.libraries, LibraryKind::Tones, id)?;
    let current = song.libraries.tones[index].clone();
    let mut next = current.clone();
    if let Some(value) = &fields.name {
        next.name = value.clone();
    }
    if let Some(value) = fields.wave {
        next.wave = value;
    }
    if let Some(value) = fields.attack {
        next.attack = value;
    }
    if let Some(value) = fields.decay {
        next.decay = value;
    }
    if let Some(value) = fields.sustain {
        next.sustain = value;
    }
    if let Some(value) = fields.release {
        next.release = value;
    }
    if let Some(value) = fields.vibrato {
        next.vibrato = value;
    }
    let changed = next != current;
    if mode == SnapshotMode::Fresh && !changed {
        return Ok(OperationOutput::ToneUpdated {
            tone: current,
            changed: false,
        });
    }
    if mode == SnapshotMode::Fresh {
        app.push_undo();
    }
    open_song_mut(app)?.libraries.tones[index] = next.clone();
    app.mark_edited();
    Ok(OperationOutput::ToneUpdated {
        tone: next,
        changed,
    })
}

/// Set instrument fields (fresh mode).
pub(crate) fn update_instrument(
    app: &mut App,
    id: u32,
    fields: InstrumentFields,
) -> Result<OperationOutput, OperationError> {
    apply_instrument(app, id, fields, SnapshotMode::Fresh)
}

/// Instrument session apply for the Instruments page editor.
pub(crate) fn update_instrument_session(
    app: &mut App,
    id: u32,
    fields: InstrumentFields,
) -> Result<OperationOutput, OperationError> {
    apply_instrument(app, id, fields, SnapshotMode::Session)
}

fn apply_instrument(
    app: &mut App,
    id: u32,
    fields: InstrumentFields,
    mode: SnapshotMode,
) -> Result<OperationOutput, OperationError> {
    if let Some(value) = fields.key
        && !(INSTRUMENT_KEY_MIN..=INSTRUMENT_KEY_MAX).contains(&value)
    {
        return Err(validation_failed(format!(
            "key must be in {INSTRUMENT_KEY_MIN}..={INSTRUMENT_KEY_MAX}"
        )));
    }
    if let Some(notes) = &fields.notes {
        if notes.is_empty() {
            return Err(validation_failed("notes must not be empty"));
        }
        if let Some(note) = notes.iter().find(|note| **note > NOTE_MAX) {
            return Err(validation_failed(format!(
                "note {note} must be in 0..={NOTE_MAX}"
            )));
        }
    }
    if let Some(value) = fields.decay
        && value > TONE_TIME_MAX
    {
        return Err(validation_failed(format!(
            "decay must be in 0..={TONE_TIME_MAX}"
        )));
    }
    if let Some(value) = fields.sustain
        && value > TONE_SUSTAIN_MAX
    {
        return Err(validation_failed(format!(
            "sustain must be in 0..={TONE_SUSTAIN_MAX}"
        )));
    }
    if let Some(value) = fields.velocity
        && value > INSTRUMENT_VELOCITY_MAX
    {
        return Err(validation_failed(format!(
            "velocity must be in 0..={INSTRUMENT_VELOCITY_MAX}"
        )));
    }
    let song = open_song(app)?;
    let index = item_index(&song.libraries, LibraryKind::Instruments, id)?;
    let current = song.libraries.instruments[index].clone();
    if let Some(value) = fields.key
        && value != current.key
    {
        let referenced = references::instrument_key_refs(Some(song), current.key);
        if !referenced.is_empty() {
            return Err(validation_failed(format!(
                "key {:X} is used by {}",
                current.key,
                referenced.join(", ")
            )));
        }
        if song
            .libraries
            .instruments
            .iter()
            .any(|other| other.id != id && other.key == value)
        {
            return Err(validation_failed(format!("key {value:X} is already taken")));
        }
    }
    let mut next = current.clone();
    if let Some(value) = fields.key {
        next.key = value;
    }
    if let Some(value) = &fields.abbr {
        next.abbr = value.clone();
    }
    if let Some(value) = &fields.name {
        next.name = value.clone();
    }
    if let Some(value) = fields.wave {
        next.wave = value;
    }
    if let Some(value) = &fields.notes {
        next.notes = value.clone();
    }
    if let Some(value) = fields.decay {
        next.decay = value;
    }
    if let Some(value) = fields.sustain {
        next.sustain = value;
    }
    if let Some(value) = fields.velocity {
        next.velocity = value;
    }
    let changed = next != current;
    if mode == SnapshotMode::Fresh && !changed {
        return Ok(OperationOutput::InstrumentUpdated {
            instrument: current,
            changed: false,
        });
    }
    if mode == SnapshotMode::Fresh {
        app.push_undo();
    }
    open_song_mut(app)?.libraries.instruments[index] = next.clone();
    app.mark_edited();
    Ok(OperationOutput::InstrumentUpdated {
        instrument: next,
        changed,
    })
}
