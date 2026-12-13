//! The Drums editor's pure grid reducer (seam 20): keys and clicks over the two
//! 16-cell rows become new rows plus a cursor, with no state or audio of its own.
//!
//! The Library Drums page owns the snapshot, the write and the audition; this module
//! only decides what a key means for `(basic, final, cursor)`.

use crate::model::drum::{DRUM_CELLS, DrumRow};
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
        DrumsKey::Up | DrumsKey::Down => cursor.0 = (row + 1) % 2,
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

/// Click-cycle one cell: hold, then the existing instrument keys ascending, then hold.
/// `None` means the cell already ends the cycle.
pub fn cycle(
    basic: &DrumRow,
    final_row: &DrumRow,
    row: usize,
    step: usize,
    keys: &[u8],
) -> Option<Reduced> {
    let row = row.min(1);
    let step = step.min(DRUM_CELLS - 1);
    let mut basic = *basic;
    let mut final_row = *final_row;
    let current = if row == 0 {
        basic[step]
    } else {
        final_row[step]
    };
    let next = match current {
        None => keys.first().copied(),
        Some(value) => keys
            .iter()
            .position(|candidate| *candidate == value)
            .and_then(|index| keys.get(index + 1))
            .copied(),
    };
    if next == current {
        return None;
    }
    cell(&mut basic, &mut final_row, row, step, next);
    Some(Reduced {
        basic,
        final_row,
        cursor: (row, step),
    })
}

fn cell(basic: &mut DrumRow, final_row: &mut DrumRow, row: usize, step: usize, value: Option<u8>) {
    if row == 0 {
        basic[step] = value;
    } else {
        final_row[step] = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tone::Wave;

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
    fn a_click_cycle_walks_hold_then_existing_keys_then_hold() {
        let basic = [None; DRUM_CELLS];
        let final_row = [None; DRUM_CELLS];
        let keys = [1, 6];
        let first = cycle(&basic, &final_row, 0, 2, &keys).expect("first step");
        assert_eq!(first.basic[2], Some(1));
        let second = cycle(&first.basic, &first.final_row, 0, 2, &keys).expect("second step");
        assert_eq!(second.basic[2], Some(6));
        let third = cycle(&second.basic, &second.final_row, 0, 2, &keys).expect("third step");
        assert_eq!(third.basic[2], None);
        assert_eq!(cycle(&third.basic, &third.final_row, 0, 2, &[]), None);
    }
}
