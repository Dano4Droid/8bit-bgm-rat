//! The bass and drum loops from the source `generate_music`.

use super::engine::Engine;
use super::{BASE_HIGHEST_NOTE, GeneratorError};

/// Bass degrees from a bass cell digit.
const DEGREE_OFFSETS: [(u8, i32); 4] = [(1, 7), (2, 12), (3, 19), (4, 24)];
/// The source's bounded search order.
const ADJUSTMENTS: [i32; 7] = [0, -1, 1, -2, 2, -3, 3];

impl Engine<'_> {
    /// Fill the bass and (when the layout enables them) drum lanes before the melody.
    pub(crate) fn generate_accompaniment(&mut self) -> Result<(), GeneratorError> {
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
                let row = if loc / 16 < 7 {
                    &bass_pattern.basic
                } else {
                    &bass_pattern.final_row
                };
                match row[tick] {
                    None => None,
                    Some(0) => Some(-1),
                    Some(degree) => Some(self.bass_note(chord_idx, degree, loc)?),
                }
            };
            self.bass[loc] = bass_note;

            if let Some(drum_pattern) = &drum_pattern {
                let pattern = if (loc / 16) % 4 < 3 {
                    &drum_pattern.basic
                } else {
                    &drum_pattern.final_row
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
