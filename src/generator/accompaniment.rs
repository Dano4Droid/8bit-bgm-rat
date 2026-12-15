//! The bass and drum loops from the source `generate_music`.

use crate::model::song::RowChoice;

use super::engine::Engine;
use super::spans::entry_span_specs;
use super::{BASE_HIGHEST_NOTE, GeneratorError};

/// The bass and drums row choices for whole-song generation, one pair per bar.
///
/// Bars are 1-based here: bass uses `final` from its start bar onward, drums use
/// `final` from their start bar and every fourth bar after it. A start of `0` means
/// the lane never uses `final`, as does a start beyond the bar count. The defaults
/// (bass 8, drums 4) reproduce the rows the fixed rules used before these settings.
pub(crate) fn song_row_choices(
    bass_final_bar: u16,
    drums_final_bar: u16,
    bars: usize,
) -> Vec<(RowChoice, RowChoice)> {
    (0..bars)
        .map(|bar| {
            (
                final_from(bass_final_bar, bar),
                drums_final_from(drums_final_bar, bar),
            )
        })
        .collect()
}

fn final_reached(start: u16, bar: usize) -> bool {
    let start = usize::from(start);
    start > 0 && bar + 1 >= start
}

fn final_from(start: u16, bar: usize) -> RowChoice {
    if final_reached(start, bar) {
        RowChoice::Final
    } else {
        RowChoice::Basic
    }
}

fn drums_final_from(start: u16, bar: usize) -> RowChoice {
    if final_reached(start, bar) && (bar + 1 - usize::from(start)).is_multiple_of(4) {
        RowChoice::Final
    } else {
        RowChoice::Basic
    }
}

/// Bass degrees from a bass cell digit.
const DEGREE_OFFSETS: [(u8, i32); 4] = [(1, 7), (2, 12), (3, 19), (4, 24)];
/// The source's bounded search order.
const ADJUSTMENTS: [i32; 7] = [0, -1, 1, -2, 2, -3, 3];

/// Resolve one library bass degree for a preview through the ported bass step.
///
/// The preview uses the selected progression entry (normally entry 0) and the song's
/// transpose; the result is `None` for a hold, `Some(-1)` for a rest and a pitch
/// otherwise.
pub fn preview_bass_note(
    progression: &crate::model::chord::Chord,
    entry: usize,
    degree: u8,
    params: &crate::model::song::GeneratorParams,
    library: &crate::model::library::Library,
) -> Result<Option<i16>, GeneratorError> {
    let specs = entry_span_specs(progression, entry)?;
    let engine = Engine::new(params.clone(), library, specs, 16, 0)?;
    if degree == 0 {
        return Ok(Some(-1));
    }
    engine.bass_note(0, degree, 0).map(Some)
}

impl Engine<'_> {
    /// Fill the bass and (when the layout enables them) drum lanes before the melody.
    ///
    /// `row_choices` holds one explicit bass/drums row pair per bar, in bar order;
    /// missing entries stay `basic`. The choices are kept on the engine so song
    /// splitting can record them as pattern provenance.
    pub(crate) fn generate_accompaniment(
        &mut self,
        row_choices: &[(RowChoice, RowChoice)],
    ) -> Result<(), GeneratorError> {
        self.row_choices = row_choices.to_vec();
        self.row_choices.resize(
            self.total_len.div_ceil(16),
            (RowChoice::Basic, RowChoice::Basic),
        );
        let bass_pattern = self
            .library
            .bass(self.params.bass)
            .ok_or(GeneratorError::NoBass(self.params.bass))?
            .clone();
        let drum_pattern = if self.layout.drums {
            Some(
                self.library
                    .drums(self.params.drums)
                    .ok_or(GeneratorError::NoDrums(self.params.drums))?
                    .clone(),
            )
        } else {
            None
        };
        self.cur_chord_idx = -1;
        self.cur_chord_loc = -1;

        for loc in 0..self.total_len {
            let (chord_idx, _) = self.chord_at(loc as isize);
            if chord_idx as isize > self.cur_chord_idx {
                self.chord_list = chord_idx;
                self.cur_chord_idx = chord_idx as isize;
                self.cur_chord_loc = loc as isize;
            }
            let tick = loc % 16;
            let repeat = self.chord_lists[chord_idx].repeat;
            let bass_note = if let Some(source_idx) = repeat {
                let target =
                    self.chord_lists[source_idx].loc as isize + loc as isize - self.cur_chord_loc;
                self.bass.get(target as usize).copied().flatten()
            } else {
                let row = match self.row_choices[loc / 16].0 {
                    RowChoice::Basic => &bass_pattern.basic,
                    RowChoice::Final => &bass_pattern.final_row,
                };
                match row[tick] {
                    None => None,
                    Some(0) => Some(-1),
                    Some(degree) => Some(self.bass_note(chord_idx, degree, loc)?),
                }
            };
            self.bass[loc] = bass_note;

            if let Some(drum_pattern) = &drum_pattern {
                let pattern = match self.row_choices[loc / 16].1 {
                    RowChoice::Basic => &drum_pattern.basic,
                    RowChoice::Final => &drum_pattern.final_row,
                };
                self.drums[loc] = pattern[tick];
            }
        }
        Ok(())
    }

    /// One bass cell: root fold, degree offset, then the bounded `[0, -1, 1, ...]` search.
    fn bass_note(&self, chord_idx: usize, degree: u8, loc: usize) -> Result<i16, GeneratorError> {
        let chord = &self.chord_lists[chord_idx];
        let add = DEGREE_OFFSETS
            .iter()
            .find(|(cell, _)| *cell == degree)
            .map(|(_, offset)| *offset)
            .ok_or(GeneratorError::NoValidBass {
                chord: self.chord_label.clone(),
                bar: (loc / 16) as u16,
                degree,
            })?;
        let mut base_root = 12 + i32::from(self.params.transpose) + i32::from(chord.base);
        while base_root + 24 > BASE_HIGHEST_NOTE {
            base_root -= 12;
        }
        for adjust in ADJUSTMENTS {
            let note = base_root + add + adjust;
            let pitch_class = (note - i32::from(self.params.transpose)).rem_euclid(12);
            if matches!(chord.notes_origin[pitch_class as usize], 1..=3) {
                // The source would emit a negative note; the spec clamps it to a rest.
                return Ok(note.max(-1) as i16);
            }
        }
        Err(GeneratorError::NoValidBass {
            chord: self.chord_label.clone(),
            bar: (loc / 16) as u16,
            degree,
        })
    }
}
