//! Row cycling and reset for the regeneration form: optional rows wrap
//! through the `unchanged` sentinel before their generator-form domains.

use crate::model::layout::Layout;
use crate::model::library::Library;
use crate::model::song::RowChoice;
use crate::ui::generator::{BASS_QUANTIZE, DENSITIES, LOWEST_NOTES, TRANSPOSE_MAX, TRANSPOSE_MIN};

use super::{RegenerationForm, Row};

/// The optional boolean domain in display order (`unchanged` precedes it).
const USE16_VALUES: [bool; 2] = [true, false];
/// The row-choice domain in display order.
const ROW_CHOICES: [RowChoice; 2] = [RowChoice::Basic, RowChoice::Final];

impl RegenerationForm {
    /// Apply one `Left`/`Right` step to a field row, cycling optional rows
    /// through the `unchanged` sentinel. Returns whether it was an edit.
    pub fn cycle(&mut self, row: Row, delta: i32, library: &Library) -> bool {
        match row {
            Row::KeepSeed => {
                if self.seed_blank() {
                    self.keep_seed = !self.keep_seed;
                    true
                } else {
                    false
                }
            }
            Row::Bass => {
                let ids: Vec<u32> = library.bass.iter().map(|bass| bass.id).collect();
                self.bass = cycle_option(self.bass, &ids, delta);
                true
            }
            Row::Drums => {
                let ids: Vec<u32> = library.drums.iter().map(|drums| drums.id).collect();
                self.drums = cycle_option(self.drums, &ids, delta);
                true
            }
            Row::BassQuantize => {
                self.bass_quantize = cycle_option(self.bass_quantize, &BASS_QUANTIZE, delta);
                true
            }
            Row::MeloTone => {
                let ids: Vec<u32> = library.tones.iter().map(|tone| tone.id).collect();
                self.melo_tone = cycle_option(self.melo_tone, &ids, delta);
                true
            }
            Row::SubTone => {
                let ids: Vec<u32> = library.tones.iter().map(|tone| tone.id).collect();
                self.sub_tone = cycle_option(self.sub_tone, &ids, delta);
                true
            }
            Row::LowestNote => {
                self.melo_lowest_note = cycle_option(self.melo_lowest_note, &LOWEST_NOTES, delta);
                true
            }
            Row::Density => {
                self.melo_density = cycle_option(self.melo_density, &DENSITIES, delta);
                true
            }
            Row::Use16 => {
                self.melo_use16 = cycle_option(self.melo_use16, &USE16_VALUES, delta);
                true
            }
            Row::Transpose => {
                let values: Vec<i8> = (TRANSPOSE_MIN..=TRANSPOSE_MAX).collect();
                self.transpose = cycle_option(self.transpose, &values, delta);
                true
            }
            Row::Layout => {
                self.layout = cycle_option(self.layout, &Layout::ALL, delta);
                true
            }
            Row::BassRow => {
                self.bass_row = cycle_option(self.bass_row, &ROW_CHOICES, delta);
                true
            }
            Row::DrumsRow => {
                self.drums_row = cycle_option(self.drums_row, &ROW_CHOICES, delta);
                true
            }
            _ => false,
        }
    }

    /// Reset one override row to `unchanged`.
    pub fn reset_override(&mut self, row: Row) {
        match row {
            Row::Bass => self.bass = None,
            Row::Drums => self.drums = None,
            Row::BassQuantize => self.bass_quantize = None,
            Row::MeloTone => self.melo_tone = None,
            Row::SubTone => self.sub_tone = None,
            Row::LowestNote => self.melo_lowest_note = None,
            Row::Density => self.melo_density = None,
            Row::Use16 => self.melo_use16 = None,
            Row::Transpose => self.transpose = None,
            Row::Layout => self.layout = None,
            Row::BassRow => self.bass_row = None,
            Row::DrumsRow => self.drums_row = None,
            _ => {}
        }
    }
}

/// Cycle an optional value through the `unchanged` sentinel (index 0) then
/// `values` in order, wrapping both directions.
fn cycle_option<T: Copy + PartialEq>(current: Option<T>, values: &[T], delta: i32) -> Option<T> {
    if values.is_empty() {
        return current;
    }
    let index = match current {
        None => 0,
        Some(value) => values
            .iter()
            .position(|candidate| *candidate == value)
            .map_or(0, |index| index as i32 + 1),
    };
    let len = values.len() as i32 + 1;
    let next = (index + delta).rem_euclid(len);
    if next == 0 {
        None
    } else {
        Some(values[(next - 1) as usize])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_cycling_wraps_through_unchanged_in_both_directions_and_reset_clears() {
        let mut form = RegenerationForm::default();
        let values = [10_u8, 20];
        assert_eq!(cycle_option(None, &values, 1), Some(10));
        assert_eq!(cycle_option(Some(20), &values, 1), None);
        assert_eq!(cycle_option(None, &values, -1), Some(20));
        assert_eq!(cycle_option(Some(10), &values, -1), None);
        form.bass = Some(3);
        form.reset_override(Row::Bass);
        assert_eq!(form.bass, None);
    }
}
