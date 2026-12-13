//! The song document: metadata, generator settings, patterns, arrangement and playback.

use serde::{Deserialize, Serialize};

use super::chord::ChordSpan;
use super::ids::{BassId, ChordId, DrumId, PatternId, PresetId, ToneId};
use super::layout::Layout;
use super::library::Library;
use super::step::Step;

/// Marker for a song file.
pub const SONG_FORMAT: &str = "8bit-bgm-rat-song";
/// Document version accepted by this build.
pub const FORMAT_VERSION: u32 = 1;
/// Number of steps in every pattern.
pub const PATTERN_STEPS: usize = 16;
/// Lowest generation length in bars.
pub const BARS_MIN: u16 = 1;
/// Highest generation length in bars.
pub const BARS_MAX: u16 = 256;

/// Free-form song identification.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SongMetadata {
    pub title: String,
    pub author: String,
    pub notes: String,
}

/// The song's generator block.
///
/// `preset` is the last applied preset id, or `None` once a generator field was edited
/// by hand. `speed`, `meter` and `step` are the song defaults; patterns may override
/// them per step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SongGenerator {
    pub preset: Option<PresetId>,
    pub seed: u64,
    pub bars: u16,
    pub share_identical: bool,
    pub speed: u16,
    pub meter: super::step::Meter,
    pub step: u8,
    pub chord: ChordId,
    pub bass: BassId,
    pub bass_quantize: u8,
    pub drums: DrumId,
    pub melo_tone: ToneId,
    pub sub_tone: ToneId,
    pub melo_lowest_note: u8,
    pub melo_density: u8,
    pub melo_use16: bool,
    pub transpose: i8,
    pub layout: Layout,
}

/// The generator-settings snapshot stored on a pattern's `origin`.
///
/// It is the settings used to generate the pattern, minus the song-level `seed` (the
/// origin carries its own) and the generation length `bars`, which one-bar regeneration
/// does not consume. It keeps its own `preset` shortcut because libraries can change
/// between generations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratorParams {
    pub preset: Option<PresetId>,
    pub share_identical: bool,
    pub speed: u16,
    pub meter: super::step::Meter,
    pub step: u8,
    pub chord: ChordId,
    pub bass: BassId,
    pub bass_quantize: u8,
    pub drums: DrumId,
    pub melo_tone: ToneId,
    pub sub_tone: ToneId,
    pub melo_lowest_note: u8,
    pub melo_density: u8,
    pub melo_use16: bool,
    pub transpose: i8,
    pub layout: Layout,
}

impl From<&SongGenerator> for GeneratorParams {
    fn from(generator: &SongGenerator) -> Self {
        Self {
            preset: generator.preset,
            share_identical: generator.share_identical,
            speed: generator.speed,
            meter: generator.meter,
            step: generator.step,
            chord: generator.chord,
            bass: generator.bass,
            bass_quantize: generator.bass_quantize,
            drums: generator.drums,
            melo_tone: generator.melo_tone,
            sub_tone: generator.sub_tone,
            melo_lowest_note: generator.melo_lowest_note,
            melo_density: generator.melo_density,
            melo_use16: generator.melo_use16,
            transpose: generator.transpose,
            layout: generator.layout,
        }
    }
}

/// Regeneration provenance for a pattern: the seed and the settings that produced it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatternOrigin {
    pub seed: u64,
    pub params: GeneratorParams,
}

/// A pattern in the song's pool. Every pattern is one bar of exactly 16 steps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pattern {
    pub id: PatternId,
    pub name: String,
    pub chord_spans: Vec<ChordSpan>,
    /// `None` means the song's default layout applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<Layout>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<PatternOrigin>,
    pub steps: Vec<Step>,
}

/// Transport settings. `play_start`/`play_end` index arrangement slots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playback {
    #[serde(rename = "loop")]
    pub looping: bool,
    pub play_start: usize,
    pub play_end: usize,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            looping: true,
            play_start: 0,
            play_end: 0,
        }
    }
}

/// A self-contained song file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Song {
    pub format: String,
    pub version: u32,
    pub libraries: Library,
    pub metadata: SongMetadata,
    pub generator: SongGenerator,
    pub patterns: Vec<Pattern>,
    pub arrangement: Vec<PatternId>,
    pub playback: Playback,
}

impl Song {
    /// The pattern with `id`, if present.
    pub fn pattern(&self, id: PatternId) -> Option<&Pattern> {
        self.patterns.iter().find(|pattern| pattern.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::defaults::builtin_library;
    use crate::model::layout::Layout;
    use crate::model::note::DrumKey;
    use crate::model::step::{LaneStep, Meter};

    fn generator() -> SongGenerator {
        SongGenerator {
            preset: Some(0),
            seed: 123456789,
            bars: 8,
            share_identical: true,
            speed: 216,
            meter: Meter::COMMON,
            step: 16,
            chord: 0,
            bass: 4,
            bass_quantize: 14,
            drums: 4,
            melo_tone: 11,
            sub_tone: 11,
            melo_lowest_note: 28,
            melo_density: 2,
            melo_use16: true,
            transpose: 0,
            layout: Layout::SUB_DRUMS,
        }
    }

    fn two_span_pattern() -> Pattern {
        let mask = crate::model::chord::ChordMask::parse("209019030909").unwrap();
        let other = crate::model::chord::ChordMask::parse("901093090920").unwrap();

        let mut steps = vec![Step::empty(); PATTERN_STEPS];
        steps[0].melody = LaneStep {
            note: crate::model::note::LaneNote::Pitch(36),
            tone: Some(11),
            volume: Some(6),
            gate: Some(14),
        };
        steps[0].bass = LaneStep {
            note: crate::model::note::LaneNote::Hold,
            tone: Some(11),
            volume: Some(7),
            gate: Some(14),
        };
        steps[0].drums = LaneStep::drum(DrumKey::new(1).unwrap());
        steps[4].drums = LaneStep::hold();

        Pattern {
            id: 0,
            name: "Verse".into(),
            chord_spans: vec![
                crate::model::chord::ChordSpan::new(0, mask),
                crate::model::chord::ChordSpan {
                    loc: 8,
                    notes: other,
                    base: Some(2),
                },
            ],
            layout: None,
            origin: Some(PatternOrigin {
                seed: 123456789,
                params: GeneratorParams::from(&generator()),
            }),
            steps,
        }
    }

    fn song() -> Song {
        Song {
            format: SONG_FORMAT.into(),
            version: FORMAT_VERSION,
            libraries: builtin_library().unwrap(),
            metadata: SongMetadata {
                title: "Demo".into(),
                author: String::new(),
                notes: String::new(),
            },
            generator: generator(),
            patterns: vec![two_span_pattern()],
            arrangement: vec![0],
            playback: Playback {
                looping: true,
                play_start: 0,
                play_end: 0,
            },
        }
    }

    #[test]
    fn song_json_is_byte_identical_after_a_second_round_trip() {
        let first = serde_json::to_string_pretty(&song()).unwrap();
        let parsed: Song = serde_json::from_str(&first).unwrap();
        let second = serde_json::to_string_pretty(&parsed).unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn round_trip_keeps_two_chord_spans_explicit_notes_and_drum_holds() {
        let json = serde_json::to_string(&song()).unwrap();
        let parsed: Song = serde_json::from_str(&json).unwrap();
        let pattern = &parsed.patterns[0];

        assert_eq!(pattern.chord_spans.len(), 2);
        assert_eq!(pattern.chord_spans[1].loc, 8);
        assert_eq!(pattern.chord_spans[1].base, Some(2));
        assert_eq!(pattern.steps[0].melody.note.pitch(), Some(36));
        assert_eq!(
            pattern.steps[0].bass.note,
            crate::model::note::LaneNote::Hold
        );
        assert_eq!(
            pattern.steps[4].drums.note,
            crate::model::note::LaneNote::Hold
        );
        assert!(json.contains("\"bass\":{\"note\":null,\"tone\":11"));
        assert!(json.contains("\"drums\":{\"note\":\":1\"}"));
    }

    #[test]
    fn canonical_key_order_starts_with_format_and_playback_uses_loop() {
        let json = serde_json::to_string(&song()).unwrap();
        assert!(
            json.starts_with("{\"format\":\"8bit-bgm-rat-song\",\"version\":1,\"libraries\":{")
        );
        assert!(json.contains("\"playback\":{\"loop\":true,\"play_start\":0,\"play_end\":0}"));
        assert!(json.contains("\"chord_spans\":[{\"loc\":0,\"notes\":\"209019030909\"},{\"loc\":8,\"notes\":\"901093090920\",\"base\":2}]"));
    }

    #[test]
    fn empty_pattern_steps_serialize_every_lane_note_explicitly() {
        let step = Step::empty();
        let json = serde_json::to_string(&step).unwrap();
        assert_eq!(json.matches("\"note\":null").count(), 5);
        assert!(!json.contains("tone"));
    }
}
