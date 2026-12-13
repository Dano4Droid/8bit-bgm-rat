//! Raw shapes of the four embedded source documents, deserialized verbatim.

use serde::Deserialize;

use super::super::tone::Wave;

#[derive(Debug, Deserialize)]
pub(super) struct RawGenerator {
    pub(super) preset: Vec<RawPreset>,
    pub(super) chords: Vec<RawChord>,
    pub(super) base: Vec<RawBass>,
    pub(super) drums: Vec<RawDrum>,
}

#[derive(Debug, Deserialize)]
pub(super) struct RawPreset {
    pub(super) speed: u16,
    pub(super) chord: u32,
    pub(super) base: u32,
    pub(super) base_quantize: u8,
    pub(super) drums: u32,
    pub(super) melo_tone: usize,
    pub(super) sub_tone: usize,
    pub(super) melo_lowest_note: u8,
    pub(super) melo_density: u8,
    pub(super) melo_use16: bool,
    pub(super) instrumentation: u8,
}

#[derive(Debug, Deserialize)]
pub(super) struct RawChord {
    pub(super) description: String,
    pub(super) progression: Vec<RawChordEntry>,
}

#[derive(Debug, Deserialize)]
pub(super) struct RawChordEntry {
    pub(super) loc: u16,
    pub(super) notes: Option<String>,
    pub(super) repeat: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(super) struct RawBass {
    pub(super) basic: String,
    #[serde(rename = "final")]
    pub(super) final_row: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct RawDrum {
    pub(super) basic: String,
    #[serde(rename = "final")]
    pub(super) final_row: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct RawTone {
    pub(super) name: String,
    pub(super) wave: Wave,
    pub(super) attack: u8,
    pub(super) decay: u8,
    pub(super) sustain: u8,
    pub(super) release: u8,
    pub(super) vibrato: u8,
}

#[derive(Debug, Deserialize)]
pub(super) struct RawInstrument {
    pub(super) key: String,
    pub(super) abbr: String,
    pub(super) name: String,
    pub(super) wave: Wave,
    pub(super) notes: Vec<u8>,
    pub(super) decay: u8,
    pub(super) sustain: u8,
    pub(super) velocity: u8,
}
