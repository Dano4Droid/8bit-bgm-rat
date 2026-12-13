//! Built-in library construction from the embedded source JSON.
//!
//! The four source files are copied verbatim into `assets/defaults/` and compiled in.
//! Conversion happens in memory at startup: ids are assigned in source order, source
//! names are renamed, and the source's on-disk encodings (`"."`, `"0"`, candidate tone
//! indices, `instrumentation`) become the document model's.

use thiserror::Error;

use super::chord::MaskParseError;
use super::layout::{Layout, LayoutError};
use super::library::Library;

mod convert;
mod source;

const GENERATOR_JSON: &str = include_str!("../../assets/defaults/generator.json");
const RHYTHM_JSON: &str = include_str!("../../assets/defaults/rhythm.json");
const TONES_JSON: &str = include_str!("../../assets/defaults/tones.json");
const PATTERNS_JSON: &str = include_str!("../../assets/defaults/patterns.json");

/// Bars in a built-in chord progression.
pub const BUILTIN_CHORD_BARS: u16 = 8;
/// Source candidate tone index -> library tone id, used only by the preset conversion.
pub const TONE_ID_BY_CANDIDATE: [u32; 6] = [11, 8, 2, 10, 6, 4];

/// Why the embedded defaults cannot be converted.
#[derive(Debug, Error)]
pub enum DefaultsError {
    #[error("built-in defaults are not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("built-in preset {index} uses unknown instrumentation {value}")]
    Instrumentation { index: usize, value: u8 },
    #[error("built-in preset {index} names tone candidate {candidate}, which has no tone id")]
    ToneCandidate { index: usize, candidate: usize },
    #[error("built-in chord {index} has a broken mask: {source}")]
    Mask {
        index: usize,
        #[source]
        source: MaskParseError,
    },
    #[error("built-in chord {index} entry at loc {loc} is neither notes nor repeat")]
    ChordEntryKind { index: usize, loc: u16 },
    #[error("built-in {kind} {index} has an unknown cell {cell:?}")]
    Cell {
        kind: &'static str,
        index: usize,
        cell: char,
    },
    #[error("built-in {kind} {index} has {len} cells, more than the 16 the model keeps")]
    TooManyCells {
        kind: &'static str,
        index: usize,
        len: usize,
    },
    #[error("built-in rhythm {index} has a cell {value} that is not 0, -1 or null")]
    RhythmCell { index: usize, value: i8 },
    #[error("built-in instrument {index} has a key {key:?} that is not one hex digit")]
    InstrumentKey { index: usize, key: String },
    #[error("built-in layout {layout:?} is not legal: {source}")]
    Layout {
        layout: Layout,
        #[source]
        source: LayoutError,
    },
}

/// Convert the embedded defaults into the built-in library.
pub fn builtin_library() -> Result<Library, DefaultsError> {
    convert::convert_all(GENERATOR_JSON, RHYTHM_JSON, TONES_JSON, PATTERNS_JSON)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::bass::PATTERN_CELLS;
    use crate::model::drum::{DRUM_CELLS, DrumPattern};
    use crate::model::note::{DrumKey, LaneNote};
    use crate::model::rhythm::{RHYTHM_STEPS, RhythmCell};
    use crate::model::validation::validate_library;

    #[test]
    fn builtin_counts_match_seam_nine() {
        let library = builtin_library().unwrap();
        assert_eq!(library.presets.len(), 8);
        assert_eq!(library.chords.len(), 24);
        assert_eq!(library.bass.len(), 8);
        assert_eq!(library.drums.len(), 8);
        assert_eq!(library.rhythms.len(), 63);
        assert_eq!(library.tones.len(), 16);
        assert_eq!(library.instruments.len(), 6);
    }

    #[test]
    fn builtin_library_passes_validation() {
        let library = builtin_library().unwrap();
        validate_library(&library).unwrap();
    }

    #[test]
    fn ids_are_assigned_in_source_order() {
        let library = builtin_library().unwrap();
        for (index, preset) in library.presets.iter().enumerate() {
            assert_eq!(preset.id as usize, index);
            assert_eq!(preset.name, format!("Preset {}", index + 1));
        }
        for (index, rhythm) in library.rhythms.iter().enumerate() {
            assert_eq!(rhythm.id as usize, index);
            assert_eq!(rhythm.name, format!("Rhythm {}", index + 1));
        }
        for (index, tone) in library.tones.iter().enumerate() {
            assert_eq!(tone.id as usize, index);
        }
        for (index, instrument) in library.instruments.iter().enumerate() {
            assert_eq!(instrument.id as usize, index);
        }
    }

    #[test]
    fn preset_zero_converts_names_layout_and_tone_candidates() {
        let library = builtin_library().unwrap();
        let preset = &library.presets[0];
        assert_eq!(preset.speed, 216);
        assert_eq!(preset.chord, 0);
        assert_eq!(preset.bass, 4);
        assert_eq!(preset.bass_quantize, 14);
        assert_eq!(preset.drums, 4);
        assert_eq!(preset.melo_tone, 11);
        assert_eq!(preset.sub_tone, 11);
        assert_eq!(preset.melo_lowest_note, 28);
        assert_eq!(preset.melo_density, 2);
        assert!(preset.melo_use16);
        assert_eq!(preset.layout, Layout::SUB_DRUMS);

        let candidate_five = &library.presets[2];
        assert_eq!(candidate_five.melo_tone, 4);
        assert_eq!(candidate_five.layout, Layout::REVERB);
    }

    #[test]
    fn chord_descriptions_become_names_with_eight_bars() {
        let library = builtin_library().unwrap();
        let chord = &library.chords[0];
        assert_eq!(chord.name, "I - VIIb");
        assert_eq!(chord.bars, 8);
        assert_eq!(chord.entries.len(), 9);
        assert_eq!(chord.entries[0].notes.unwrap().as_string(), "209019030909");
        assert_eq!(chord.entries[4].repeat, Some(0));
        assert_eq!(chord.entries[4].notes, None);
    }

    #[test]
    fn bass_dots_and_zeros_become_holds_and_rests() {
        let library = builtin_library().unwrap();
        let pattern = &library.bass[0];
        assert_eq!(pattern.name, "Bass 1");
        let mut expected: [Option<u8>; PATTERN_CELLS] = [None; PATTERN_CELLS];
        expected[0] = Some(4);
        expected[6] = Some(4);
        expected[12] = Some(0);
        expected[14] = Some(4);
        expected[15] = Some(4);
        assert_eq!(pattern.basic, expected);
    }

    #[test]
    fn drum_zero_becomes_null_and_digits_become_keys() {
        let library = builtin_library().unwrap();
        let pattern = &library.drums[0];
        assert_eq!(pattern.name, "Drums 1");
        let mut expected: [Option<u8>; DRUM_CELLS] = [None; DRUM_CELLS];
        expected[0] = Some(1);
        expected[12] = Some(1);
        assert_eq!(pattern.basic, expected);
        assert_eq!(pattern.final_row[14], Some(3));
        assert_eq!(pattern.final_row[15], None);

        // A drum library row's holds round-trip as JSON null.
        let json = serde_json::to_string(pattern).unwrap();
        let parsed: DrumPattern = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, *pattern);
        assert!(json.contains(
            "\"basic\":[1,null,null,null,null,null,null,null,null,null,null,null,1,null,null,null]"
        ));
    }

    #[test]
    fn every_rhythm_is_sixteen_cells_and_the_17_cell_array_loses_a_trailing_null() {
        let library = builtin_library().unwrap();
        assert_eq!(
            library
                .rhythms
                .iter()
                .map(|rhythm| rhythm.steps.len())
                .collect::<Vec<_>>(),
            vec![RHYTHM_STEPS; library.rhythms.len()]
        );
        assert_eq!(
            library.rhythms[10].steps,
            [
                RhythmCell::Onset,
                RhythmCell::Hold,
                RhythmCell::Hold,
                RhythmCell::Hold,
                RhythmCell::Hold,
                RhythmCell::Hold,
                RhythmCell::Hold,
                RhythmCell::Onset,
                RhythmCell::Hold,
                RhythmCell::Hold,
                RhythmCell::Hold,
                RhythmCell::Onset,
                RhythmCell::Onset,
                RhythmCell::Onset,
                RhythmCell::Hold,
                RhythmCell::Hold,
            ]
        );
        let with_rests = library
            .rhythms
            .iter()
            .filter(|rhythm| rhythm.steps.contains(&RhythmCell::Rest))
            .count();
        assert_eq!(with_rests, 11);
    }

    #[test]
    fn instruments_keep_their_waves_sweeps_and_numeric_keys() {
        let library = builtin_library().unwrap();
        let first = &library.instruments[0];
        assert_eq!(first.key, 1);
        assert_eq!(first.abbr, "BD");
        assert_eq!(first.notes, vec![36, 24]);
        let keys: Vec<u8> = library.instruments.iter().map(|i| i.key).collect();
        assert_eq!(keys, vec![1, 2, 3, 5, 6, 7]);
        assert_eq!(first.wave, super::super::tone::Wave::Noise);
    }

    #[test]
    fn a_drum_step_hold_stays_null_and_a_key_prints_its_hex_spelling() {
        let json = serde_json::to_string(&LaneNote::Hold).unwrap();
        assert_eq!(json, "null");
        let json = serde_json::to_string(&LaneNote::DrumKey(DrumKey::new(10).unwrap())).unwrap();
        assert_eq!(json, "\":a\"");
    }
}
