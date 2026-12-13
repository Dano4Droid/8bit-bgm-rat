//! The Drums editor's pure grid reducer (seam 20) and its audition rule.
//!
//! `reduce` is a pure function over the two 16-cell rows, the cursor and an input key.
//! `perform` wraps it for a live editor: an instrument entry auditions only when the
//! transport is stopped, while the write itself happens during playback too.
//!
//! The Library Drums page (ticket 10) consumes this reducer; until then only the tests
//! exercise it.
#![allow(dead_code)]

use crate::audio::Audio;
use crate::model::drum::{DRUM_CELLS, DrumPattern, DrumRow};
use crate::model::ids::{InstrumentId, ToneId};
use crate::model::instrument::Instrument;

/// One key press the Drums grid understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumsKey {
    /// A hex key `1..=15`.
    Hex(u8),
    /// `0` or `Space`: write a hold and advance.
    Hold,
    /// `Backspace`: write a hold and step back.
    HoldBack,
    /// `Ctrl+C`: copy basic over final as one mutation.
    CopyBasic,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
}

/// A successful reducer outcome: both rows and the new cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reduced {
    pub basic: DrumRow,
    pub final_row: DrumRow,
    pub cursor: (usize, usize),
}

/// Apply `key` to a copy of the rows; `None` means nothing may change.
pub fn reduce(
    basic: &DrumRow,
    final_row: &DrumRow,
    cursor: (usize, usize),
    key: DrumsKey,
    instruments: &[Instrument],
) -> Option<Reduced> {
    let (row, step) = cursor;
    let row = row.min(1);
    let step = step.min(DRUM_CELLS - 1);
    let mut basic = *basic;
    let mut final_row = *final_row;
    let mut cursor = (row, step);
    match key {
        DrumsKey::Hex(hex) => {
            if !instruments.iter().any(|instrument| instrument.key == hex) {
                return None;
            }
            cell(&mut basic, &mut final_row, row, step, Some(hex));
            cursor.1 = (step + 1).min(DRUM_CELLS - 1);
        }
        DrumsKey::Hold => {
            cell(&mut basic, &mut final_row, row, step, None);
            cursor.1 = (step + 1).min(DRUM_CELLS - 1);
        }
        DrumsKey::HoldBack => {
            cell(&mut basic, &mut final_row, row, step, None);
            cursor.1 = step.saturating_sub(1);
        }
        DrumsKey::CopyBasic => {
            final_row = basic;
        }
        DrumsKey::Up => cursor.0 = (row + 1) % 2,
        DrumsKey::Down => cursor.0 = (row + 1) % 2,
        DrumsKey::Left => cursor.1 = (step + DRUM_CELLS - 1) % DRUM_CELLS,
        DrumsKey::Right => cursor.1 = (step + 1) % DRUM_CELLS,
        DrumsKey::Home => cursor.1 = 0,
        DrumsKey::End => cursor.1 = DRUM_CELLS - 1,
    }
    Some(Reduced {
        basic,
        final_row,
        cursor,
    })
}

fn cell(basic: &mut DrumRow, final_row: &mut DrumRow, row: usize, step: usize, value: Option<u8>) {
    if row == 0 {
        basic[step] = value;
    } else {
        final_row[step] = value;
    }
}

/// A live Drums grid: the two rows and the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrumsGrid {
    pub basic: DrumRow,
    pub final_row: DrumRow,
    pub cursor: (usize, usize),
}

impl DrumsGrid {
    /// A grid with both rows holding.
    pub fn empty() -> Self {
        Self {
            basic: [None; DRUM_CELLS],
            final_row: [None; DRUM_CELLS],
            cursor: (0, 0),
        }
    }

    /// The grid for a library pattern, at the basic row's first cell.
    pub fn from_pattern(pattern: &DrumPattern) -> Self {
        Self {
            basic: pattern.basic,
            final_row: pattern.final_row,
            cursor: (0, 0),
        }
    }

    /// Apply a key; returns whether the rows changed and auditions when stopped.
    pub fn perform(
        &mut self,
        key: DrumsKey,
        instruments: &[Instrument],
        playing: bool,
        tone: ToneId,
        audio: &mut dyn Audio,
    ) -> bool {
        let Some(reduced) = reduce(&self.basic, &self.final_row, self.cursor, key, instruments)
        else {
            return false;
        };
        let changed = reduced.basic != self.basic || reduced.final_row != self.final_row;
        self.basic = reduced.basic;
        self.final_row = reduced.final_row;
        self.cursor = reduced.cursor;
        if changed
            && !playing
            && let DrumsKey::Hex(hex) = key
            && let Some(instrument) = instruments.iter().find(|item| item.key == hex)
        {
            let id: InstrumentId = instrument.id;
            audio.preview_instrument(hex, id, tone);
        }
        changed
    }

    /// Click-cycle the cursor cell: hold -> existing keys ascending -> hold.
    pub fn cycle_cell(&mut self, row: usize, step: usize, instruments: &[Instrument]) -> bool {
        let row = row.min(1);
        let step = step.min(DRUM_CELLS - 1);
        self.cursor = (row, step);
        let mut keys: Vec<u8> = instruments
            .iter()
            .map(|instrument| instrument.key)
            .collect();
        keys.sort_unstable();
        keys.dedup();
        let current = if row == 0 {
            self.basic[step]
        } else {
            self.final_row[step]
        };
        let next = match current {
            None => keys.first().copied(),
            Some(value) => {
                let position = keys.iter().position(|key| *key == value);
                match position {
                    Some(index) if index + 1 < keys.len() => Some(keys[index + 1]),
                    _ => None,
                }
            }
        };
        if row == 0 {
            self.basic[step] = next;
        } else {
            self.final_row[step] = next;
        }
        next != current
    }

    /// The cell under the cursor.
    pub fn current(&self) -> Option<u8> {
        if self.cursor.0 == 0 {
            self.basic[self.cursor.1]
        } else {
            self.final_row[self.cursor.1]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tone::Wave;
    use crate::ui::test_support::{Call, RecordingAudio};

    fn instruments() -> Vec<Instrument> {
        vec![
            Instrument {
                id: 0,
                key: 1,
                abbr: "BD".into(),
                name: "Bass Drum".into(),
                wave: Wave::Noise,
                notes: vec![36],
                decay: 8,
                sustain: 0,
                velocity: 100,
            },
            Instrument {
                id: 1,
                key: 6,
                abbr: "HH".into(),
                name: "Hi Hat".into(),
                wave: Wave::Noise,
                notes: vec![48],
                decay: 4,
                sustain: 0,
                velocity: 80,
            },
        ]
    }

    #[test]
    fn a_matching_hex_key_overwrites_and_advances_but_stops_at_fifteen() {
        let basic = [None; DRUM_CELLS];
        let final_row = [None; DRUM_CELLS];
        let reduced = reduce(
            &basic,
            &final_row,
            (0, 14),
            DrumsKey::Hex(6),
            &instruments(),
        )
        .expect("matching key");
        assert_eq!(reduced.basic[14], Some(6));
        assert_eq!(reduced.cursor, (0, 15));
        let reduced = reduce(
            &reduced.basic,
            &reduced.final_row,
            (0, 15),
            DrumsKey::Hex(1),
            &instruments(),
        )
        .expect("matching key");
        assert_eq!(reduced.basic[15], Some(1));
        assert_eq!(reduced.cursor, (0, 15));
    }

    #[test]
    fn a_key_with_no_instrument_returns_none_and_moves_nothing() {
        let basic = [None; DRUM_CELLS];
        let final_row = [None; DRUM_CELLS];
        assert_eq!(
            reduce(&basic, &final_row, (0, 3), DrumsKey::Hex(9), &instruments()),
            None
        );
    }

    #[test]
    fn zero_space_and_backspace_write_a_hold() {
        let mut basic = [None; DRUM_CELLS];
        basic[4] = Some(1);
        let final_row = [None; DRUM_CELLS];
        let reduced = reduce(&basic, &final_row, (0, 4), DrumsKey::Hold, &instruments()).unwrap();
        assert_eq!(reduced.basic[4], None);
        assert_eq!(reduced.cursor, (0, 5));
        let reduced = reduce(
            &basic,
            &final_row,
            (0, 4),
            DrumsKey::HoldBack,
            &instruments(),
        )
        .unwrap();
        assert_eq!(reduced.basic[4], None);
        assert_eq!(reduced.cursor, (0, 3));
    }

    #[test]
    fn control_c_copies_basic_over_final_as_one_mutation() {
        let mut basic = [None; DRUM_CELLS];
        basic[0] = Some(1);
        basic[15] = Some(6);
        let final_row = [Some(6); DRUM_CELLS];
        let reduced = reduce(
            &basic,
            &final_row,
            (1, 7),
            DrumsKey::CopyBasic,
            &instruments(),
        )
        .unwrap();
        assert_eq!(reduced.final_row, basic);
        assert_eq!(reduced.cursor, (1, 7));
    }

    #[test]
    fn arrows_wrap_across_steps_and_rows() {
        let basic = [None; DRUM_CELLS];
        let final_row = [None; DRUM_CELLS];
        assert_eq!(
            reduce(&basic, &final_row, (0, 0), DrumsKey::Left, &instruments())
                .unwrap()
                .cursor,
            (0, 15)
        );
        assert_eq!(
            reduce(&basic, &final_row, (1, 15), DrumsKey::Right, &instruments())
                .unwrap()
                .cursor,
            (1, 0)
        );
        assert_eq!(
            reduce(&basic, &final_row, (0, 5), DrumsKey::Up, &instruments())
                .unwrap()
                .cursor,
            (1, 5)
        );
    }

    #[test]
    fn entry_writes_while_playing_but_auditions_only_when_stopped() {
        let (mut audio, log) = RecordingAudio::new();
        let mut grid = DrumsGrid::empty();
        assert!(grid.perform(DrumsKey::Hex(1), &instruments(), true, 0, &mut audio));
        assert_eq!(grid.basic[0], Some(1));
        assert!(log.borrow().is_empty(), "no audition while playing");

        assert!(grid.perform(DrumsKey::Hex(6), &instruments(), false, 0, &mut audio));
        assert_eq!(grid.basic[1], Some(6));
        assert_eq!(log.borrow().as_slice(), &[Call::Instrument(6, 1, 0)]);
    }

    #[test]
    fn a_click_cycle_walks_hold_then_existing_keys_then_hold() {
        let mut grid = DrumsGrid::empty();
        assert!(grid.cycle_cell(0, 2, &instruments()));
        assert_eq!(grid.basic[2], Some(1));
        assert!(grid.cycle_cell(0, 2, &instruments()));
        assert_eq!(grid.basic[2], Some(6));
        assert!(grid.cycle_cell(0, 2, &instruments()));
        assert_eq!(grid.basic[2], None);
    }

    #[test]
    fn sixteen_null_cells_round_trip_through_json() {
        let pattern = DrumPattern {
            id: 0,
            name: "empty".into(),
            basic: [None; DRUM_CELLS],
            final_row: [None; DRUM_CELLS],
        };
        let json = serde_json::to_string(&pattern).unwrap();
        let parsed: DrumPattern = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, pattern);
        assert_eq!(json.matches("null").count(), 32);
    }
}
