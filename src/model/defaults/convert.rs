//! Raw source shapes and their conversion into the document model.
//!
//! Names, encodings and ids differ between the source JSON and the model: candidate
//! tone indices become tone ids, `instrumentation` becomes a layout, source strings
//! become 16-cell rows, and ids are assigned in source order.

use super::super::bass::BassPattern;
use super::super::chord::{Chord, ChordEntry, ChordMask};
use super::super::drum::DrumPattern;
use super::super::instrument::Instrument;
use super::super::layout::Layout;
use super::super::library::Library;
use super::super::note::DrumKey;
use super::super::preset::Preset;
use super::super::rhythm::{RHYTHM_STEPS, Rhythm, RhythmCell};
use super::super::tone::Tone;
use super::{BUILTIN_CHORD_BARS, DefaultsError, TONE_ID_BY_CANDIDATE};

/// Parse the four source documents and convert them into a complete library.
pub(super) fn convert_all(
    generator_json: &str,
    rhythm_json: &str,
    tones_json: &str,
    patterns_json: &str,
) -> Result<Library, DefaultsError> {
    let generator: RawGenerator = serde_json::from_str(generator_json)?;
    let rhythms: Vec<Vec<Option<i8>>> = serde_json::from_str(rhythm_json)?;
    let tones: Vec<RawTone> = serde_json::from_str(tones_json)?;
    let instruments: Vec<RawInstrument> = serde_json::from_str(patterns_json)?;

    Ok(Library {
        presets: convert_presets(&generator.preset)?,
        chords: convert_chords(&generator.chords)?,
        bass: convert_bass(&generator.base)?,
        drums: convert_drums(&generator.drums)?,
        rhythms: convert_rhythms(&rhythms)?,
        tones: convert_tones(tones),
        instruments: convert_instruments(instruments)?,
    })
}

use super::source::*;

fn convert_presets(raw: &[RawPreset]) -> Result<Vec<Preset>, DefaultsError> {
    raw.iter()
        .enumerate()
        .map(|(index, preset)| {
            let layout = Layout::from_instrumentation(preset.instrumentation).ok_or(
                DefaultsError::Instrumentation {
                    index,
                    value: preset.instrumentation,
                },
            )?;
            layout
                .validate()
                .map_err(|source| DefaultsError::Layout { layout, source })?;
            Ok(Preset {
                id: index as u32,
                name: format!("Preset {}", index + 1),
                speed: preset.speed,
                chord: preset.chord,
                bass: preset.base,
                bass_quantize: preset.base_quantize,
                drums: preset.drums,
                melo_tone: tone_id(index, preset.melo_tone)?,
                sub_tone: tone_id(index, preset.sub_tone)?,
                melo_lowest_note: preset.melo_lowest_note,
                melo_density: preset.melo_density,
                melo_use16: preset.melo_use16,
                layout,
            })
        })
        .collect()
}

fn tone_id(index: usize, candidate: usize) -> Result<u32, DefaultsError> {
    TONE_ID_BY_CANDIDATE
        .get(candidate)
        .copied()
        .ok_or(DefaultsError::ToneCandidate { index, candidate })
}

fn convert_chords(raw: &[RawChord]) -> Result<Vec<Chord>, DefaultsError> {
    raw.iter()
        .enumerate()
        .map(|(index, chord)| {
            let entries = chord
                .progression
                .iter()
                .map(|entry| convert_chord_entry(index, entry))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Chord {
                id: index as u32,
                name: chord.description.clone(),
                bars: BUILTIN_CHORD_BARS,
                entries,
            })
        })
        .collect()
}

fn convert_chord_entry(index: usize, entry: &RawChordEntry) -> Result<ChordEntry, DefaultsError> {
    match (&entry.notes, entry.repeat) {
        (Some(notes), None) => {
            let mask =
                ChordMask::parse(notes).map_err(|source| DefaultsError::Mask { index, source })?;
            Ok(ChordEntry::notes(entry.loc, mask, None))
        }
        (None, Some(repeat)) => Ok(ChordEntry::repeat(entry.loc, repeat)),
        _ => Err(DefaultsError::ChordEntryKind {
            index,
            loc: entry.loc,
        }),
    }
}

fn bass_cell(digit: char) -> Option<Option<u8>> {
    match digit {
        '.' => Some(None),
        '0' => Some(Some(0)),
        '1'..='4' => Some(Some(digit as u8 - b'0')),
        _ => None,
    }
}

fn convert_bass(raw: &[RawBass]) -> Result<Vec<BassPattern>, DefaultsError> {
    raw.iter()
        .enumerate()
        .map(|(index, pattern)| {
            Ok(BassPattern {
                id: index as u32,
                name: format!("Bass {}", index + 1),
                basic: cell_row("bass", index, &pattern.basic, bass_cell)?,
                final_row: cell_row("bass", index, &pattern.final_row, bass_cell)?,
            })
        })
        .collect()
}

fn convert_drums(raw: &[RawDrum]) -> Result<Vec<DrumPattern>, DefaultsError> {
    raw.iter()
        .enumerate()
        .map(|(index, pattern)| {
            let cell = |digit: char| match digit {
                '0' => Some(None),
                '1'..='9' => Some(Some(digit as u8 - b'0')),
                _ => None,
            };
            Ok(DrumPattern {
                id: index as u32,
                name: format!("Drums {}", index + 1),
                basic: cell_row("drum", index, &pattern.basic, cell)?,
                final_row: cell_row("drum", index, &pattern.final_row, cell)?,
            })
        })
        .collect()
}

/// Convert a fixed-width source string into a 16-cell row.
fn cell_row<const N: usize>(
    kind: &'static str,
    index: usize,
    text: &str,
    convert: impl Fn(char) -> Option<Option<u8>>,
) -> Result<[Option<u8>; N], DefaultsError> {
    let mut chars = text.chars();
    let mut row = [None; N];
    for cell in row.iter_mut() {
        let Some(digit) = chars.next() else {
            break;
        };
        *cell = convert(digit).ok_or(DefaultsError::Cell {
            kind,
            index,
            cell: digit,
        })?;
    }
    if chars.next().is_some() {
        return Err(DefaultsError::TooManyCells {
            kind,
            index,
            len: text.chars().count(),
        });
    }
    Ok(row)
}

fn convert_rhythms(raw: &[Vec<Option<i8>>]) -> Result<Vec<Rhythm>, DefaultsError> {
    raw.iter()
        .enumerate()
        .map(|(index, cells)| {
            if cells.len() > RHYTHM_STEPS {
                let extra = cells[RHYTHM_STEPS..].iter().flatten().count();
                if extra > 0 {
                    return Err(DefaultsError::TooManyCells {
                        kind: "rhythm",
                        index,
                        len: cells.len(),
                    });
                }
            }
            let mut steps = [RhythmCell::Hold; RHYTHM_STEPS];
            for (step, cell) in steps.iter_mut().zip(cells) {
                *step = match cell {
                    None => RhythmCell::Hold,
                    Some(0) => RhythmCell::Onset,
                    Some(-1) => RhythmCell::Rest,
                    Some(value) => {
                        return Err(DefaultsError::RhythmCell {
                            index,
                            value: *value,
                        });
                    }
                };
            }
            Ok(Rhythm {
                id: index as u32,
                name: format!("Rhythm {}", index + 1),
                steps,
            })
        })
        .collect()
}

fn convert_tones(raw: Vec<RawTone>) -> Vec<Tone> {
    raw.into_iter()
        .enumerate()
        .map(|(index, tone)| Tone {
            id: index as u32,
            name: tone.name,
            wave: tone.wave,
            attack: tone.attack,
            decay: tone.decay,
            sustain: tone.sustain,
            release: tone.release,
            vibrato: tone.vibrato,
        })
        .collect()
}

fn convert_instruments(raw: Vec<RawInstrument>) -> Result<Vec<Instrument>, DefaultsError> {
    raw.into_iter()
        .enumerate()
        .map(|(index, instrument)| {
            let key = DrumKey::parse(&instrument.key)
                .map(DrumKey::get)
                .ok_or_else(|| DefaultsError::InstrumentKey {
                    index,
                    key: instrument.key.clone(),
                })?;
            Ok(Instrument {
                id: index as u32,
                key,
                abbr: instrument.abbr,
                name: instrument.name,
                wave: instrument.wave,
                notes: instrument.notes,
                decay: instrument.decay,
                sustain: instrument.sustain,
                velocity: instrument.velocity,
            })
        })
        .collect()
}
