//! Row cycling: the enumerated sets, preset application and the row value helpers.

use crate::model::ids::{BassId, ChordId, DrumId, PresetId, ToneId};
use crate::model::layout::Layout;
use crate::model::library::Library;
use crate::model::note::{SONG_SPEEDS, STEP_DENOMINATORS};
use crate::model::step::Meter;

use super::*;

impl GeneratorForm {
    /// Apply one `←`/`→` step to `row`: enumerated rows cycle, booleans toggle.
    pub fn cycle(&mut self, row: Row, delta: i32, library: &Library) {
        match row {
            Row::Preset => {
                let ids: Vec<PresetId> = library.presets.iter().map(|preset| preset.id).collect();
                let next = match self.preset {
                    Some(current) => cycle_value(current, &ids, delta),
                    None if delta > 0 => ids.first().copied().unwrap_or(0),
                    None => ids.last().copied().unwrap_or(0),
                };
                if let Some(preset) = library.preset(next) {
                    self.apply_preset(preset);
                }
            }
            Row::ShareIdentical => {
                self.share_identical = toggle(self.share_identical);
                self.edited();
            }
            Row::Transpose => {
                let count = i32::from(TRANSPOSE_MAX) - i32::from(TRANSPOSE_MIN) + 1;
                self.transpose = cycle_index(
                    i32::from(self.transpose),
                    i32::from(TRANSPOSE_MIN),
                    count,
                    delta,
                ) as i8;
                self.edited();
            }
            Row::KeepNotes => self.keep_notes = toggle(self.keep_notes),
            Row::Chord => {
                let ids: Vec<ChordId> = library.chords.iter().map(|chord| chord.id).collect();
                self.chord = cycle_value(self.chord, &ids, delta);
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
                self.speed = cycle_value(self.speed, &SONG_SPEEDS, delta);
                self.edited();
            }
            Row::Meter => {
                self.meter = cycle_value(self.meter, &Meter::ALL, delta);
                self.edited();
            }
            Row::StepNote => {
                self.step = cycle_value(self.step, &STEP_DENOMINATORS, delta);
                self.edited();
            }
            Row::Bass => {
                let ids: Vec<BassId> = library.bass.iter().map(|pattern| pattern.id).collect();
                self.bass = cycle_value(self.bass, &ids, delta);
                self.edited();
            }
            Row::BassQuantize => {
                self.bass_quantize = cycle_value(self.bass_quantize, &BASS_QUANTIZE, delta);
                self.edited();
            }
            Row::Drums => {
                let ids: Vec<DrumId> = library.drums.iter().map(|pattern| pattern.id).collect();
                self.drums = cycle_value(self.drums, &ids, delta);
                self.edited();
            }
            Row::MeloTone => {
                self.melo_tone = self.cycle_tone(self.melo_tone, delta, library);
                self.edited();
            }
            Row::SubTone => {
                self.sub_tone = self.cycle_tone(self.sub_tone, delta, library);
                self.edited();
            }
            Row::LowestNote => {
                self.melo_lowest_note = cycle_value(self.melo_lowest_note, &LOWEST_NOTES, delta);
                self.edited();
            }
            Row::Density => {
                self.melo_density = cycle_value(self.melo_density, &DENSITIES, delta);
                self.edited();
            }
            Row::Use16 => {
                self.melo_use16 = toggle(self.melo_use16);
                self.edited();
            }
            Row::Layout => {
                self.layout = cycle_value(self.layout, &Layout::ALL, delta);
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

fn cycle_value<T: Copy + PartialEq>(current: T, values: &[T], delta: i32) -> T {
    if values.is_empty() {
        return current;
    }
    let index = values
        .iter()
        .position(|value| *value == current)
        .unwrap_or(0);
    let next = (index as i32 + delta).rem_euclid(values.len() as i32) as usize;
    values[next]
}

fn cycle_index(current: i32, min: i32, count: i32, delta: i32) -> i32 {
    let index = (current - min).rem_euclid(count);
    min + (index + delta).rem_euclid(count)
}
