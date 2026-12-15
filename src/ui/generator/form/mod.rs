//! The generator overlay's form: the editable values and the row cycle rules.

use crate::generator::Timing;
use crate::model::ids::{BassId, ChordId, DrumId, PresetId, ToneId};
use crate::model::layout::Layout;
use crate::model::library::Library;
use crate::model::preset::Preset;
use crate::model::song::{BARS_MAX, GeneratorParams, SongGenerator};
use crate::model::step::Meter;

/// Bass-quantize values the source offers.
pub(crate) const BASS_QUANTIZE: [u8; 4] = [12, 13, 14, 15];
/// Melody lowest-note options the source offers.
pub(crate) const LOWEST_NOTES: [u8; 6] = [28, 29, 30, 31, 32, 33];
/// Melody density options the source offers.
pub(crate) const DENSITIES: [u8; 3] = [0, 2, 4];
/// Transpose range: twelve buttons at `i - 5` in the source.
pub(crate) const TRANSPOSE_MIN: i8 = -5;
pub(crate) const TRANSPOSE_MAX: i8 = 6;

mod cycle;
mod rows;

pub(crate) use rows::{GeneratorTarget, Row};

/// The overlay's editable values, initialized from the open song's generator block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GeneratorForm {
    pub preset: Option<PresetId>,
    pub seed: u64,
    pub bars: u16,
    pub share_identical: bool,
    pub transpose: i8,
    pub keep_notes: bool,
    pub chord: ChordId,
    pub pattern_chord: ChordId,
    pub pattern_entry: usize,
    pub speed: u16,
    pub meter: Meter,
    pub step: u8,
    pub bass: BassId,
    pub bass_quantize: u8,
    pub bass_final_bar: u16,
    pub drums: DrumId,
    pub drums_final_bar: u16,
    pub melo_tone: ToneId,
    pub sub_tone: ToneId,
    pub melo_lowest_note: u8,
    pub melo_density: u8,
    pub melo_use16: bool,
    pub layout: Layout,
}

impl GeneratorForm {
    /// Seed the form from the open song's generator block.
    pub fn from_generator(generator: &SongGenerator) -> Self {
        Self {
            preset: generator.preset,
            seed: generator.seed,
            bars: generator.bars,
            share_identical: generator.share_identical,
            transpose: generator.transpose,
            keep_notes: true,
            chord: generator.chord,
            pattern_chord: generator.chord,
            pattern_entry: 0,
            speed: generator.speed,
            meter: generator.meter,
            step: generator.step,
            bass: generator.bass,
            bass_quantize: generator.bass_quantize,
            bass_final_bar: generator.bass_final_bar,
            drums: generator.drums,
            drums_final_bar: generator.drums_final_bar,
            melo_tone: generator.melo_tone,
            sub_tone: generator.sub_tone,
            melo_lowest_note: generator.melo_lowest_note,
            melo_density: generator.melo_density,
            melo_use16: generator.melo_use16,
            layout: generator.layout,
        }
    }

    /// The song generator block Generate song writes.
    pub fn to_generator(&self) -> SongGenerator {
        SongGenerator {
            preset: self.preset,
            seed: self.seed,
            bars: self.bars,
            share_identical: self.share_identical,
            speed: self.speed,
            meter: self.meter,
            step: self.step,
            chord: self.chord,
            bass: self.bass,
            bass_quantize: self.bass_quantize,
            bass_final_bar: self.bass_final_bar,
            drums: self.drums,
            drums_final_bar: self.drums_final_bar,
            melo_tone: self.melo_tone,
            sub_tone: self.sub_tone,
            melo_lowest_note: self.melo_lowest_note,
            melo_density: self.melo_density,
            melo_use16: self.melo_use16,
            transpose: self.transpose,
            layout: self.layout,
        }
    }

    /// The settings snapshot a Generate pattern (or Regenerate) consumes.
    pub fn params(&self) -> GeneratorParams {
        GeneratorParams {
            preset: self.preset,
            share_identical: self.share_identical,
            speed: self.speed,
            meter: self.meter,
            step: self.step,
            chord: self.pattern_chord,
            bass: self.bass,
            bass_quantize: self.bass_quantize,
            bass_final_bar: self.bass_final_bar,
            drums: self.drums,
            drums_final_bar: self.drums_final_bar,
            melo_tone: self.melo_tone,
            sub_tone: self.sub_tone,
            melo_lowest_note: self.melo_lowest_note,
            melo_density: self.melo_density,
            melo_use16: self.melo_use16,
            transpose: self.transpose,
            layout: self.layout,
        }
    }

    /// The form's own timing, which a generated pattern carries as step-0 overrides.
    pub fn timing(&self) -> Timing {
        Timing {
            speed: self.speed,
            meter: self.meter,
            step: self.step,
        }
    }

    /// The number of entries in the pattern chord progression, at least one.
    pub fn entry_count(&self, library: &Library) -> usize {
        library
            .chord(self.pattern_chord)
            .map_or(1, |chord| chord.entries.len().max(1))
    }

    /// Accumulate one digit into a typed row, clamped to the row's maximum.
    pub fn type_digit(&mut self, row: Row, digit: u8) {
        match row {
            Row::Seed => {
                self.seed = self
                    .seed
                    .saturating_mul(10)
                    .saturating_add(u64::from(digit));
            }
            Row::Bars => {
                let value = u32::from(self.bars) * 10 + u32::from(digit);
                self.bars = value.min(u32::from(BARS_MAX)) as u16;
            }
            Row::BassFinalBar => {
                let value = u32::from(self.bass_final_bar) * 10 + u32::from(digit);
                self.bass_final_bar = value.min(u32::from(BARS_MAX)) as u16;
            }
            Row::DrumsFinalBar => {
                let value = u32::from(self.drums_final_bar) * 10 + u32::from(digit);
                self.drums_final_bar = value.min(u32::from(BARS_MAX)) as u16;
            }
            _ => return,
        }
        self.edited();
    }

    /// Zero a typed row.
    pub fn zero(&mut self, row: Row) {
        match row {
            Row::Seed => self.seed = 0,
            Row::Bars => self.bars = 0,
            Row::BassFinalBar => self.bass_final_bar = 0,
            Row::DrumsFinalBar => self.drums_final_bar = 0,
            _ => return,
        }
        self.edited();
    }

    /// Apply a library preset's fields to the form; never generates.
    pub(crate) fn apply_preset(&mut self, preset: &Preset) {
        self.preset = Some(preset.id);
        self.speed = preset.speed;
        self.chord = preset.chord;
        self.pattern_chord = preset.chord;
        self.pattern_entry = 0;
        self.bass = preset.bass;
        self.bass_quantize = preset.bass_quantize;
        self.drums = preset.drums;
        self.melo_tone = preset.melo_tone;
        self.sub_tone = preset.sub_tone;
        self.melo_lowest_note = preset.melo_lowest_note;
        self.melo_density = preset.melo_density;
        self.melo_use16 = preset.melo_use16;
        self.layout = preset.layout;
    }

    /// Any manual field edit drops the preset shortcut.
    fn edited(&mut self) {
        self.preset = None;
    }
}

/// Accumulate one digit into a typed bar row, clamped to the song maximum.
fn typed_value(current: u16, digit: u8) -> u16 {
    let value = u32::from(current) * 10 + u32::from(digit);
    value.min(u32::from(BARS_MAX)) as u16
}
