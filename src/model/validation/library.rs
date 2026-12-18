//! Library-level validation: ids, keys, item ranges and preset references.

use super::super::bass::BASS_DEGREE_MAX;
use super::super::instrument::{INSTRUMENT_KEY_MAX, INSTRUMENT_KEY_MIN, INSTRUMENT_VELOCITY_MAX};
use super::super::library::Library;
use super::super::note::NOTE_MAX;
use super::super::tone::{TONE_SUSTAIN_MAX, TONE_TIME_MAX};
use super::{
    ValidationError, check_bass_quantize, check_chord, check_density, check_layout,
    check_lowest_note, check_references, check_speed, ensure_unique_ids,
};

/// Validate a library bundle on its own: template load or a song's embedded libraries.
pub fn validate_library(library: &Library) -> Result<(), ValidationError> {
    ensure_unique_ids("preset", library.presets.iter().map(|preset| preset.id))?;
    ensure_unique_ids("chord", library.chords.iter().map(|chord| chord.id))?;
    ensure_unique_ids("bass", library.bass.iter().map(|pattern| pattern.id))?;
    ensure_unique_ids("drum", library.drums.iter().map(|pattern| pattern.id))?;
    ensure_unique_ids("rhythm", library.rhythms.iter().map(|rhythm| rhythm.id))?;
    ensure_unique_ids("tone", library.tones.iter().map(|tone| tone.id))?;
    ensure_unique_ids(
        "instrument",
        library.instruments.iter().map(|instrument| instrument.id),
    )?;

    let mut keys = std::collections::HashSet::new();
    for key in library.instrument_keys() {
        if !keys.insert(key) {
            return Err(ValidationError::DuplicateInstrumentKey { key });
        }
    }

    if library.tones.is_empty() {
        return Err(ValidationError::EmptyField {
            context: "library".into(),
            field: "tones",
        });
    }

    if !library.rhythms.is_empty()
        && !library
            .rhythms
            .iter()
            .any(|rhythm| rhythm.starts_with_onset())
    {
        return Err(ValidationError::NoRhythmOnset);
    }

    for tone in &library.tones {
        let context = format!("tone {}", tone.id);
        for (field, value, limit, allowed) in [
            ("attack", tone.attack, TONE_TIME_MAX, "0..=240"),
            ("decay", tone.decay, TONE_TIME_MAX, "0..=240"),
            ("sustain", tone.sustain, TONE_SUSTAIN_MAX, "0..=100"),
            ("release", tone.release, TONE_TIME_MAX, "0..=240"),
            ("vibrato", tone.vibrato, TONE_TIME_MAX, "0..=240"),
        ] {
            if value > limit {
                return Err(ValidationError::OutOfRange {
                    context: context.clone(),
                    field,
                    value: i64::from(value),
                    allowed,
                });
            }
        }
    }

    for instrument in &library.instruments {
        let context = format!("instrument {}", instrument.id);
        if !(INSTRUMENT_KEY_MIN..=INSTRUMENT_KEY_MAX).contains(&instrument.key) {
            return Err(ValidationError::OutOfRange {
                context,
                field: "key",
                value: i64::from(instrument.key),
                allowed: "1..=15",
            });
        }
        if instrument.notes.is_empty() {
            return Err(ValidationError::EmptyField {
                context,
                field: "notes",
            });
        }
        if let Some(note) = instrument.notes.iter().find(|note| **note > NOTE_MAX) {
            return Err(ValidationError::OutOfRange {
                context,
                field: "notes",
                value: i64::from(*note),
                allowed: "0..=59",
            });
        }
        for (field, value, limit, allowed) in [
            ("decay", instrument.decay, TONE_TIME_MAX, "0..=240"),
            ("sustain", instrument.sustain, TONE_SUSTAIN_MAX, "0..=100"),
            (
                "velocity",
                instrument.velocity,
                INSTRUMENT_VELOCITY_MAX,
                "0..=100",
            ),
        ] {
            if value > limit {
                return Err(ValidationError::OutOfRange {
                    context: context.clone(),
                    field,
                    value: i64::from(value),
                    allowed,
                });
            }
        }
    }

    for preset in &library.presets {
        let context = format!("preset {}", preset.id);
        check_speed(&context, preset.speed)?;
        check_bass_quantize(&context, preset.bass_quantize)?;
        check_lowest_note(&context, preset.melo_lowest_note)?;
        check_density(&context, preset.melo_density)?;
        check_layout(&context, preset.layout)?;
        for (kind, present, id) in [
            ("chord", library.chord(preset.chord).is_some(), preset.chord),
            ("bass", library.bass(preset.bass).is_some(), preset.bass),
            ("drums", library.drums(preset.drums).is_some(), preset.drums),
            (
                "tone",
                library.tone(preset.melo_tone).is_some(),
                preset.melo_tone,
            ),
            (
                "tone",
                library.tone(preset.sub_tone).is_some(),
                preset.sub_tone,
            ),
        ] {
            if !present {
                return Err(ValidationError::MissingReference {
                    context: context.clone(),
                    kind,
                    id,
                });
            }
        }
    }

    for chord in &library.chords {
        check_chord(chord)?;
    }

    for pattern in &library.bass {
        let context = format!("bass pattern {}", pattern.id);
        if let Some(degree) = pattern
            .basic
            .iter()
            .chain(pattern.final_row.iter())
            .flatten()
            .find(|degree| **degree > BASS_DEGREE_MAX)
        {
            return Err(ValidationError::OutOfRange {
                context,
                field: "cells",
                value: i64::from(*degree),
                allowed: "0..=4",
            });
        }
    }

    for pattern in &library.drums {
        let context = format!("drum pattern {}", pattern.id);
        for key in pattern.keys() {
            if !(INSTRUMENT_KEY_MIN..=INSTRUMENT_KEY_MAX).contains(&key) {
                return Err(ValidationError::OutOfRange {
                    context,
                    field: "cells",
                    value: i64::from(key),
                    allowed: "1..=15",
                });
            }
            if library.instrument_by_key(key).is_none() {
                return Err(ValidationError::MissingDrumKey { context, key });
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests;
