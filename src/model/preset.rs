//! Library presets: a named snapshot of the generator fields.

use serde::{Deserialize, Serialize};

use super::ids::{BassId, ChordId, DrumId, PresetId, ToneId};
use super::layout::Layout;

/// A library preset. Applying one copies its fields into the generator form; it carries
/// no meter or step, so applying it leaves the song's meter/step unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preset {
    pub id: PresetId,
    pub name: String,
    /// Source raw tempo; displayed BPM is [`super::note::bpm`] of this speed.
    pub speed: u16,
    pub chord: ChordId,
    pub bass: BassId,
    pub bass_quantize: u8,
    pub drums: DrumId,
    pub melo_tone: ToneId,
    pub sub_tone: ToneId,
    pub melo_lowest_note: u8,
    pub melo_density: u8,
    pub melo_use16: bool,
    pub layout: Layout,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_serializes_in_field_order_with_the_layout_last() {
        let preset = Preset {
            id: 0,
            name: "Preset 1".into(),
            speed: 216,
            chord: 0,
            bass: 4,
            bass_quantize: 14,
            drums: 4,
            melo_tone: 11,
            sub_tone: 11,
            melo_lowest_note: 28,
            melo_density: 2,
            melo_use16: true,
            layout: Layout::SUB_DRUMS,
        };
        assert_eq!(
            serde_json::to_string(&preset).unwrap(),
            "{\"id\":0,\"name\":\"Preset 1\",\"speed\":216,\"chord\":0,\"bass\":4,\
             \"bass_quantize\":14,\"drums\":4,\"melo_tone\":11,\"sub_tone\":11,\
             \"melo_lowest_note\":28,\"melo_density\":2,\"melo_use16\":true,\
             \"layout\":{\"sub\":true,\"drums\":true,\"reverb\":false}}"
        );
    }
}
