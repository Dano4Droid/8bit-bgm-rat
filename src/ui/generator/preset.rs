//! The preset-carried generator fields, shared by the overlay and the Presets editor.

use crate::model::ids::{BassId, ChordId, DrumId, PresetId, ToneId};
use crate::model::layout::Layout;
use crate::model::library::Library;
use crate::model::preset::Preset;
use crate::model::song::SongGenerator;
use crate::model::step::Meter;
use crate::ui::operations::PresetFields;

/// The generator fields a library preset carries, mapped between a preset,
/// a generator block and the operation field payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PresetCarriedFields {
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

impl PresetCarriedFields {
    /// The carried fields of `preset`.
    pub fn from_preset(preset: &Preset) -> Self {
        Self {
            speed: preset.speed,
            chord: preset.chord,
            bass: preset.bass,
            bass_quantize: preset.bass_quantize,
            drums: preset.drums,
            melo_tone: preset.melo_tone,
            sub_tone: preset.sub_tone,
            melo_lowest_note: preset.melo_lowest_note,
            melo_density: preset.melo_density,
            melo_use16: preset.melo_use16,
            layout: preset.layout,
        }
    }

    /// Only the carried fields of `generator`.
    pub fn from_generator(generator: &SongGenerator) -> Self {
        Self {
            speed: generator.speed,
            chord: generator.chord,
            bass: generator.bass,
            bass_quantize: generator.bass_quantize,
            drums: generator.drums,
            melo_tone: generator.melo_tone,
            sub_tone: generator.sub_tone,
            melo_lowest_note: generator.melo_lowest_note,
            melo_density: generator.melo_density,
            melo_use16: generator.melo_use16,
            layout: generator.layout,
        }
    }

    /// Write every carried field onto `generator`, leaving all others alone.
    pub fn apply_to_generator(self, generator: &mut SongGenerator) {
        generator.speed = self.speed;
        generator.chord = self.chord;
        generator.bass = self.bass;
        generator.bass_quantize = self.bass_quantize;
        generator.drums = self.drums;
        generator.melo_tone = self.melo_tone;
        generator.sub_tone = self.sub_tone;
        generator.melo_lowest_note = self.melo_lowest_note;
        generator.melo_density = self.melo_density;
        generator.melo_use16 = self.melo_use16;
        generator.layout = self.layout;
    }

    /// Build a preset with `id` and `name` carrying these fields.
    pub fn into_preset(self, id: PresetId, name: String) -> Preset {
        Preset {
            id,
            name,
            speed: self.speed,
            chord: self.chord,
            bass: self.bass,
            bass_quantize: self.bass_quantize,
            drums: self.drums,
            melo_tone: self.melo_tone,
            sub_tone: self.sub_tone,
            melo_lowest_note: self.melo_lowest_note,
            melo_density: self.melo_density,
            melo_use16: self.melo_use16,
            layout: self.layout,
        }
    }

    /// The partial-update payload setting every carried field.
    pub fn to_preset_fields(self) -> PresetFields {
        PresetFields {
            speed: Some(self.speed),
            chord: Some(self.chord),
            bass: Some(self.bass),
            bass_quantize: Some(self.bass_quantize),
            drums: Some(self.drums),
            melo_tone: Some(self.melo_tone),
            sub_tone: Some(self.sub_tone),
            melo_lowest_note: Some(self.melo_lowest_note),
            melo_density: Some(self.melo_density),
            melo_use16: Some(self.melo_use16),
            layout: Some(self.layout),
        }
    }
}

/// A fresh song's generator: preset 0's carried fields over the built-in defaults.
pub(crate) fn default_generator(builtin: &Library, seed: u64) -> SongGenerator {
    let preset = builtin.presets.first();
    let mut generator = SongGenerator {
        preset: Some(0),
        seed,
        bars: 8,
        share_identical: true,
        speed: 216,
        meter: Meter::COMMON,
        step: 16,
        chord: 0,
        bass: 0,
        bass_quantize: 14,
        bass_final_bar: 8,
        drums: 0,
        drums_final_bar: 4,
        melo_tone: 0,
        sub_tone: 0,
        melo_lowest_note: 28,
        melo_density: 2,
        melo_use16: true,
        transpose: 0,
        layout: Layout::SUB_DRUMS,
    };
    if let Some(preset) = preset {
        PresetCarriedFields::from_preset(preset).apply_to_generator(&mut generator);
    }
    generator
}
