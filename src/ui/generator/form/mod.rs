//! The generator overlay's form: the editable values and the row cycle rules.

use crate::generator::Timing;
use crate::model::ids::ChordId;
use crate::model::library::Library;
use crate::model::song::{BARS_MAX, GeneratorParams, SongGenerator};

use super::PresetCarriedFields;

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

/// The overlay's editable values: the canonical generator block plus only the
/// overlay-specific pattern chord, pattern-entry index and keep-notes flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GeneratorForm {
    pub generator: SongGenerator,
    pub pattern_chord: ChordId,
    pub pattern_entry: usize,
    pub keep_notes: bool,
}

impl GeneratorForm {
    /// Seed the form from the open song's generator block.
    pub fn from_generator(generator: &SongGenerator) -> Self {
        Self {
            generator: generator.clone(),
            pattern_chord: generator.chord,
            pattern_entry: 0,
            keep_notes: true,
        }
    }

    /// The song generator block Generate song writes.
    pub fn to_generator(&self) -> SongGenerator {
        self.generator.clone()
    }

    /// The settings snapshot a Generate pattern (or Regenerate) consumes.
    pub fn params(&self) -> GeneratorParams {
        let mut params = GeneratorParams::from(&self.generator);
        params.chord = self.pattern_chord;
        params
    }

    /// The form's own timing, which a generated pattern carries as step-0 overrides.
    pub fn timing(&self) -> Timing {
        Timing::from(&self.generator)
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
                self.generator.seed = self
                    .generator
                    .seed
                    .saturating_mul(10)
                    .saturating_add(u64::from(digit));
            }
            Row::Bars => self.generator.bars = typed_value(self.generator.bars, digit),
            Row::BassFinalBar => {
                self.generator.bass_final_bar = typed_value(self.generator.bass_final_bar, digit);
            }
            Row::DrumsFinalBar => {
                self.generator.drums_final_bar = typed_value(self.generator.drums_final_bar, digit);
            }
            _ => return,
        }
        self.edited();
    }

    /// Zero a typed row.
    pub fn zero(&mut self, row: Row) {
        match row {
            Row::Seed => self.generator.seed = 0,
            Row::Bars => self.generator.bars = 0,
            Row::BassFinalBar => self.generator.bass_final_bar = 0,
            Row::DrumsFinalBar => self.generator.drums_final_bar = 0,
            _ => return,
        }
        self.edited();
    }

    /// Apply a library preset's fields to the form; never generates.
    pub(crate) fn apply_preset(&mut self, preset: &crate::model::preset::Preset) {
        self.generator.preset = Some(preset.id);
        PresetCarriedFields::from_preset(preset).apply_to_generator(&mut self.generator);
        self.pattern_chord = preset.chord;
        self.pattern_entry = 0;
    }

    /// Any manual field edit drops the preset shortcut.
    fn edited(&mut self) {
        self.generator.preset = None;
    }
}

/// Accumulate one digit into a typed bar row, clamped to the song maximum.
fn typed_value(current: u16, digit: u8) -> u16 {
    let value = u32::from(current) * 10 + u32::from(digit);
    value.min(u32::from(BARS_MAX)) as u16
}
