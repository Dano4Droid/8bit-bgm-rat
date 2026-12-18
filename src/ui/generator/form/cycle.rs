//! Row cycling: the enumerated sets, preset application and the row value helpers.

use crate::model::ids::{BassId, ChordId, DrumId, PresetId, ToneId};
use crate::model::layout::Layout;
use crate::model::library::Library;
use crate::model::note::{SONG_SPEEDS, STEP_DENOMINATORS};
use crate::model::step::Meter;
use crate::ui::format::cycle_value;

use super::*;

impl GeneratorForm {
    /// Apply one `←`/`→` step to `row`: enumerated rows cycle, booleans toggle.
    pub fn cycle(&mut self, row: Row, delta: i32, library: &Library) {
        match row {
            Row::Preset => {
                let ids: Vec<PresetId> = library.presets.iter().map(|preset| preset.id).collect();
                let next = match self.generator.preset {
                    Some(current) => cycle_value(current, &ids, delta),
                    None if delta > 0 => ids.first().copied().unwrap_or(0),
                    None => ids.last().copied().unwrap_or(0),
                };
                if let Some(preset) = library.preset(next) {
                    self.apply_preset(preset);
                }
            }
            Row::ShareIdentical => {
                self.generator.share_identical = toggle(self.generator.share_identical);
                self.edited();
            }
            Row::Transpose => {
                let count = i32::from(TRANSPOSE_MAX) - i32::from(TRANSPOSE_MIN) + 1;
                self.generator.transpose = cycle_index(
                    i32::from(self.generator.transpose),
                    i32::from(TRANSPOSE_MIN),
                    count,
                    delta,
                ) as i8;
                self.edited();
            }
            Row::KeepNotes => self.keep_notes = toggle(self.keep_notes),
            Row::Chord => {
                let ids: Vec<ChordId> = library.chords.iter().map(|chord| chord.id).collect();
                self.generator.chord = cycle_value(self.generator.chord, &ids, delta);
                self.edited();
            }
            Row::PatternChord => {
                let ids: Vec<ChordId> = library.chords.iter().map(|chord| chord.id).collect();
                self.pattern_chord = cycle_value(self.pattern_chord, &ids, delta);
                self.pattern_entry = self
                    .pattern_entry
                    .min(self.entry_count(library).saturating_sub(1));
                self.edited();
            }
            Row::PatternEntry => {
                let count = self.entry_count(library);
                if count > 0 {
                    self.pattern_entry =
                        cycle_index(self.pattern_entry as i32, 0, count as i32, delta) as usize;
                }
                self.edited();
            }
            Row::Tempo => {
                self.generator.speed = cycle_value(self.generator.speed, &SONG_SPEEDS, delta);
                self.edited();
            }
            Row::Meter => {
                self.generator.meter = cycle_value(self.generator.meter, &Meter::ALL, delta);
                self.edited();
            }
            Row::StepNote => {
                self.generator.step = cycle_value(self.generator.step, &STEP_DENOMINATORS, delta);
                self.edited();
            }
            Row::Bass => {
                let ids: Vec<BassId> = library.bass.iter().map(|pattern| pattern.id).collect();
                self.generator.bass = cycle_value(self.generator.bass, &ids, delta);
                self.edited();
            }
            Row::BassQuantize => {
                self.generator.bass_quantize =
                    cycle_value(self.generator.bass_quantize, &BASS_QUANTIZE, delta);
                self.edited();
            }
            Row::Drums => {
                let ids: Vec<DrumId> = library.drums.iter().map(|pattern| pattern.id).collect();
                self.generator.drums = cycle_value(self.generator.drums, &ids, delta);
                self.edited();
            }
            Row::MeloTone => {
                self.generator.melo_tone =
                    self.cycle_tone(self.generator.melo_tone, delta, library);
                self.edited();
            }
            Row::SubTone => {
                self.generator.sub_tone = self.cycle_tone(self.generator.sub_tone, delta, library);
                self.edited();
            }
            Row::LowestNote => {
                self.generator.melo_lowest_note =
                    cycle_value(self.generator.melo_lowest_note, &LOWEST_NOTES, delta);
                self.edited();
            }
            Row::Density => {
                self.generator.melo_density =
                    cycle_value(self.generator.melo_density, &DENSITIES, delta);
                self.edited();
            }
            Row::Use16 => {
                self.generator.melo_use16 = toggle(self.generator.melo_use16);
                self.edited();
            }
            Row::Layout => {
                self.generator.layout = cycle_value(self.generator.layout, &Layout::ALL, delta);
                self.edited();
            }
            Row::Seed
            | Row::Bars
            | Row::BassFinalBar
            | Row::DrumsFinalBar
            | Row::GenerateSong
            | Row::GeneratePattern
            | Row::Rebuild => {}
        }
    }

    fn cycle_tone(&self, current: ToneId, delta: i32, library: &Library) -> ToneId {
        let ids: Vec<ToneId> = library.tones.iter().map(|tone| tone.id).collect();
        cycle_value(current, &ids, delta)
    }
}

fn toggle(value: bool) -> bool {
    !value
}

fn cycle_index(current: i32, min: i32, count: i32, delta: i32) -> i32 {
    let index = (current - min).rem_euclid(count);
    min + (index + delta).rem_euclid(count)
}
