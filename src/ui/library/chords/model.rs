//! Pure chord-progression validation: `bars` edits and entry rules.

use crate::model::chord::{Chord, ChordEntry, ChordMask};
use crate::model::song::{BARS_MAX, BARS_MIN};

use super::super::super::app::App;

const ROMAN: [&str; 12] = [
    "I", "bII", "II", "bIII", "III", "IV", "bV", "V", "bVI", "VI", "bVII", "VII",
];
const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

pub(crate) fn end_step(bars: u16) -> u16 {
    bars.saturating_mul(16)
}

pub(crate) fn bar_step(loc: u16) -> String {
    format!("{}.{}", loc / 16 + 1, loc % 16)
}

pub(crate) fn entries_are_valid(chord: &Chord) -> bool {
    let end = end_step(chord.bars);
    let mut previous: Option<u16> = None;
    for (index, entry) in chord.entries.iter().enumerate() {
        if entry.loc >= end || previous.is_some_and(|loc| entry.loc <= loc) {
            return false;
        }
        previous = Some(entry.loc);
        match (entry.notes, entry.repeat) {
            (Some(mask), None) => {
                if !mask.has_required_or_tone() {
                    return false;
                }
                if let Some(base) = entry.base
                    && !mask.base_fits(base)
                {
                    return false;
                }
            }
            (None, Some(target)) => {
                if target >= index {
                    return false;
                }
                let span_end = chord.entries.get(index + 1).map_or(end, |next| next.loc);
                let source_end = chord.entries.get(target + 1).map_or(end, |next| next.loc);
                let span = span_end.saturating_sub(entry.loc);
                let source = source_end.saturating_sub(chord.entries[target].loc);
                if span == 0
                    || !span.is_multiple_of(16)
                    || !source.is_multiple_of(16)
                    || span != source
                    || !entry.loc.is_multiple_of(16)
                    || !chord.entries[target].loc.is_multiple_of(16)
                {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

/// Change a progression's `bars`, refusing (never pruning) an edit that cuts a span.
pub(crate) fn change_bars(chord: &mut Chord, bars: u16) -> Result<(), String> {
    let bars = bars.clamp(BARS_MIN, BARS_MAX);
    if bars == chord.bars {
        return Ok(());
    }
    let old_end = end_step(chord.bars);
    let new_end = end_step(bars);
    if bars > chord.bars {
        for (index, entry) in chord.entries.iter().enumerate() {
            let Some(target) = entry.repeat else {
                continue;
            };
            let span_end = chord
                .entries
                .get(index + 1)
                .map_or(new_end, |next| next.loc);
            let source_end = chord
                .entries
                .get(target + 1)
                .map_or(new_end, |next| next.loc);
            let span = span_end.saturating_sub(entry.loc);
            let source = source_end.saturating_sub(chord.entries[target].loc);
            if span != source || !span.is_multiple_of(16) || !source.is_multiple_of(16) {
                return Err(format!(
                    "cannot grow to {bars} bars: repeat entry at {} would outgrow its source",
                    bar_step(entry.loc)
                ));
            }
        }
    } else {
        for (index, entry) in chord.entries.iter().enumerate() {
            if entry.loc >= new_end {
                let kind = if entry.repeat.is_some() {
                    "repeat entry"
                } else {
                    "entry"
                };
                return Err(format!(
                    "cannot shrink to {bars} bars: {kind} at {} is at or past the new end",
                    bar_step(entry.loc)
                ));
            }
            let next_end = chord.entries.get(index + 1).map(|next| next.loc);
            let span_end = next_end.unwrap_or(old_end);
            if entry.repeat.is_some() {
                if span_end > new_end {
                    return Err(format!(
                        "cannot shrink to {bars} bars: repeat span at {} is cut",
                        bar_step(entry.loc)
                    ));
                }
                let target = entry.repeat.unwrap_or(0);
                let source_end = chord
                    .entries
                    .get(target + 1)
                    .map_or(old_end, |next| next.loc);
                if source_end > new_end {
                    return Err(format!(
                        "cannot shrink to {bars} bars: repeat source at {} is cut",
                        bar_step(chord.entries[target].loc)
                    ));
                }
                let span = span_end.saturating_sub(entry.loc);
                let source = source_end.saturating_sub(chord.entries[target].loc);
                if !span.is_multiple_of(16) || !source.is_multiple_of(16) {
                    return Err(format!(
                        "cannot shrink to {bars} bars: repeat span at {} is not whole bars",
                        bar_step(entry.loc)
                    ));
                }
            } else if next_end.is_some_and(|next| next > new_end) {
                return Err(format!(
                    "cannot shrink to {bars} bars: span at {} would be cut",
                    bar_step(entry.loc)
                ));
            }
        }
    }
    chord.bars = bars;
    Ok(())
}

pub(crate) fn builtin_mask(app: &App) -> ChordMask {
    app.builtin
        .chords
        .first()
        .and_then(|chord| chord.entries.first())
        .and_then(|entry| entry.notes)
        .unwrap_or_else(|| ChordMask::parse("209019030909").expect("built-in mask"))
}

pub(crate) fn builtin_entry(app: &App) -> ChordEntry {
    ChordEntry::notes(0, builtin_mask(app), None)
}

pub(super) fn chord_label(mask: ChordMask, base: Option<u8>) -> String {
    let root = mask.root(base);
    let mut intervals = Vec::new();
    for (index, role) in mask.roles().iter().enumerate() {
        if role.is_chord_tone() {
            let interval = (index as u8 + 12 - root) % 12;
            intervals.push(interval);
        }
    }
    let quality = match intervals.as_slice() {
        [0, 4, 7] => "",
        [0, 3, 7] => "m",
        [0, 3, 6] => "dim",
        [0, 4, 8] => "aug",
        [0, 4, 7, 10] => "7",
        [0, 4, 7, 11] => "maj7",
        [0, 3, 7, 10] => "m7",
        [0, 3, 6, 10] => "m7b5",
        [0, 3, 6, 9] => "dim7",
        [0, 2, 7] => "sus2",
        [0, 5, 7] => "sus4",
        _ => "",
    };
    format!(
        "{} {}{}",
        ROMAN[usize::from(root)],
        NOTE_NAMES[usize::from(root)],
        quality
    )
}

pub(super) fn entry_summary(chord: &Chord, index: usize) -> String {
    let Some(entry) = chord.entries.get(index) else {
        return String::new();
    };
    if let Some(target) = entry.repeat {
        let loc = chord.entries.get(target).map_or(0, |entry| entry.loc);
        format!("repeat -> {}", bar_step(loc))
    } else if let Some(mask) = entry.notes {
        format!("{} {}", mask.as_string(), chord_label(mask, entry.base))
    } else {
        "invalid".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::chord::ChordMask;

    fn chord(bars: u16) -> Chord {
        let mask = ChordMask::parse("209019030909").unwrap();
        Chord {
            id: 0,
            name: "test".into(),
            bars,
            entries: vec![
                ChordEntry::notes(0, mask, None),
                ChordEntry::notes(16, mask, None),
                ChordEntry::repeat(32, 0),
            ],
        }
    }

    #[test]
    fn bars_clamp_and_growth_keeps_equal_spans() {
        let mut value = chord(2);
        change_bars(&mut value, 3).unwrap();
        assert_eq!(value.bars, 3);
    }

    #[test]
    fn shrink_refuses_to_cut_a_repeat_span() {
        let mut value = chord(4);
        let error = change_bars(&mut value, 2).unwrap_err();
        assert!(error.contains("repeat"), "{error}");
        assert_eq!(value.bars, 4);
    }

    #[test]
    fn growth_refuses_a_trailing_repeat_that_outgrows_its_source() {
        let mask = ChordMask::parse("209019030909").unwrap();
        let mut value = Chord {
            id: 0,
            name: "tail".into(),
            bars: 2,
            entries: vec![ChordEntry::notes(0, mask, None), ChordEntry::repeat(16, 0)],
        };
        let error = change_bars(&mut value, 3).unwrap_err();
        assert!(error.contains("outgrow"), "{error}");
        assert_eq!(value.bars, 2);
    }

    #[test]
    fn a_trailing_notes_entry_may_end_at_the_shorter_end() {
        let mask = ChordMask::parse("209019030909").unwrap();
        let mut value = Chord {
            id: 0,
            name: "notes".into(),
            bars: 8,
            entries: vec![
                ChordEntry::notes(0, mask, None),
                ChordEntry::notes(96, mask, None),
            ],
        };
        change_bars(&mut value, 7).unwrap();
        assert_eq!(value.bars, 7);
        assert_eq!(value.entries.len(), 2);
    }
}
