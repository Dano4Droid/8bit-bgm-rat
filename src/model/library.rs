//! The library bundle: all seven item libraries, serialized both as a song's embedded
//! `libraries` member and as the body of a `.bgmrat-config` template.

use serde::{Deserialize, Serialize};

use super::bass::BassPattern;
use super::chord::Chord;
use super::drum::DrumPattern;
use super::ids::{BassId, ChordId, DrumId, InstrumentId, PresetId, RhythmId, ToneId};
use super::instrument::Instrument;
use super::preset::Preset;
use super::rhythm::Rhythm;
use super::tone::Tone;

/// The complete set of library items.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Library {
    pub presets: Vec<Preset>,
    pub chords: Vec<Chord>,
    pub bass: Vec<BassPattern>,
    pub drums: Vec<DrumPattern>,
    pub rhythms: Vec<Rhythm>,
    pub tones: Vec<Tone>,
    pub instruments: Vec<Instrument>,
}

impl Library {
    /// The preset with `id`, if present.
    pub fn preset(&self, id: PresetId) -> Option<&Preset> {
        self.presets.iter().find(|preset| preset.id == id)
    }

    /// The chord progression with `id`, if present.
    pub fn chord(&self, id: ChordId) -> Option<&Chord> {
        self.chords.iter().find(|chord| chord.id == id)
    }

    /// The bass pattern with `id`, if present.
    pub fn bass(&self, id: BassId) -> Option<&BassPattern> {
        self.bass.iter().find(|pattern| pattern.id == id)
    }

    /// The drum pattern with `id`, if present.
    pub fn drums(&self, id: DrumId) -> Option<&DrumPattern> {
        self.drums.iter().find(|pattern| pattern.id == id)
    }

    /// The rhythm with `id`, if present.
    pub fn rhythm(&self, id: RhythmId) -> Option<&Rhythm> {
        self.rhythms.iter().find(|rhythm| rhythm.id == id)
    }

    /// The tone with `id`, if present.
    pub fn tone(&self, id: ToneId) -> Option<&Tone> {
        self.tones.iter().find(|tone| tone.id == id)
    }

    /// The instrument with `id`, if present.
    pub fn instrument(&self, id: InstrumentId) -> Option<&Instrument> {
        self.instruments
            .iter()
            .find(|instrument| instrument.id == id)
    }

    /// The instrument whose drum key is `key`, if present.
    pub fn instrument_by_key(&self, key: u8) -> Option<&Instrument> {
        self.instruments
            .iter()
            .find(|instrument| instrument.key == key)
    }

    /// Every drum key an instrument claims.
    pub fn instrument_keys(&self) -> impl Iterator<Item = u8> + '_ {
        self.instruments.iter().map(|instrument| instrument.key)
    }
}
