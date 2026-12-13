//! Chord progression validation, including repeat span geometry.

use super::super::chord::{Chord, ChordEntry, ChordMask};
use super::super::song::{BARS_MAX, BARS_MIN};
use super::ValidationError;

/// Validate one chord progression, including repeat span geometry.
pub(crate) fn check_chord(chord: &Chord) -> Result<(), ValidationError> {
    let context = format!("chord {}", chord.id);
    if !(BARS_MIN..=BARS_MAX).contains(&chord.bars) {
        return Err(ValidationError::OutOfRange {
            context,
            field: "bars",
            value: i64::from(chord.bars),
            allowed: "1..=256",
        });
    }
    if chord.entries.is_empty() {
        return Err(ValidationError::EmptyField {
            context,
            field: "entries",
        });
    }

    let progression_end = u32::from(chord.bars) * 16;
    // Sortedness and loc range come first: repeat-span arithmetic below assumes the
    // locs are ascending, so a malformed order must be rejected before it can underflow.
    let mut previous: Option<u16> = None;
    for entry in &chord.entries {
        if previous.is_some_and(|previous| entry.loc <= previous) {
            return Err(ValidationError::UnsortedChordEntries { context });
        }
        previous = Some(entry.loc);
        if u32::from(entry.loc) >= progression_end {
            return Err(ValidationError::ChordEntryLoc {
                context,
                loc: entry.loc,
                bars: chord.bars,
            });
        }
    }
    for (index, entry) in chord.entries.iter().enumerate() {
        check_chord_entry(chord, &context, index, entry, progression_end)?;
    }
    Ok(())
}

fn check_chord_entry(
    chord: &Chord,
    context: &str,
    index: usize,
    entry: &ChordEntry,
    progression_end: u32,
) -> Result<(), ValidationError> {
    match (entry.notes, entry.repeat, entry.base) {
        (Some(mask), None, base) => {
            if !mask.has_required_or_tone() {
                return Err(ValidationError::MaskWithoutRequiredTone {
                    context: context.to_owned(),
                    field: "notes",
                });
            }
            check_base(context, "base", &mask, base)
        }
        (None, Some(target), None) => {
            if target >= index {
                return Err(ValidationError::ChordRepeatOrder {
                    context: context.to_owned(),
                    loc: entry.loc,
                    target,
                });
            }
            let source = &chord.entries[target];
            let span = next_loc(chord, index, progression_end) - entry.loc;
            let source_span = next_loc(chord, target, progression_end) - source.loc;
            if !entry.loc.is_multiple_of(16)
                || !source.loc.is_multiple_of(16)
                || span != source_span
                || !span.is_multiple_of(16)
            {
                return Err(ValidationError::ChordRepeatSpan {
                    context: context.to_owned(),
                    loc: entry.loc,
                    target,
                });
            }
            Ok(())
        }
        _ => Err(ValidationError::ChordEntryKind {
            context: context.to_owned(),
            loc: entry.loc,
        }),
    }
}

fn next_loc(chord: &Chord, index: usize, progression_end: u32) -> u16 {
    chord.entries[index + 1..]
        .first()
        .map_or(progression_end as u16, |entry| entry.loc)
}

pub(crate) fn check_base(
    context: &str,
    field: &'static str,
    mask: &ChordMask,
    base: Option<u8>,
) -> Result<(), ValidationError> {
    let Some(base) = base else {
        return Ok(());
    };
    if base > 11 {
        return Err(ValidationError::OutOfRange {
            context: context.to_owned(),
            field,
            value: i64::from(base),
            allowed: "0..=11",
        });
    }
    if !mask.base_fits(base) {
        return Err(ValidationError::InvalidChordBase {
            context: context.to_owned(),
            field,
            base,
        });
    }
    Ok(())
}
