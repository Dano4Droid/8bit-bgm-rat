//! Chord progression validation, including repeat span geometry.

use thiserror::Error;

use super::super::chord::{Chord, ChordEntry, ChordMask};
use super::super::song::{BARS_MAX, BARS_MIN};
use super::ValidationError;

/// A detailed chord-progression rule violation, naming `bars` or the
/// offending 0-based entry index so storage validation, UI entry edits and
/// the API create operation all report one rule set.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub(crate) enum ChordProgressionError {
    #[error("bars must be in 1..=256, got {0}")]
    BarsOutOfRange(u16),
    #[error("entries must contain at least one entry")]
    EmptyEntries,
    #[error(
        "entry {index}: loc {loc} must be greater than entry {previous_index}'s loc {previous_loc}"
    )]
    UnorderedEntries {
        index: usize,
        loc: u16,
        previous_index: usize,
        previous_loc: u16,
    },
    #[error("entry {index}: loc {loc} is outside the progression's {bars} bars (0..{end})")]
    LocOutOfRange {
        index: usize,
        loc: u16,
        bars: u16,
        end: u32,
    },
    #[error("entry {index}: notes mask has no 1 or 3 cell")]
    MaskWithoutRequiredOrTone { index: usize },
    #[error("entry {index}: base {base} must be in 0..=11")]
    BaseOutOfRange { index: usize, base: u8 },
    #[error("entry {index}: base {base} does not land on a 1, 2 or 3 cell in the notes mask")]
    InvalidBase { index: usize, base: u8 },
    #[error("entry {index}: repeat target {target} must be an earlier entry")]
    RepeatNotEarlier {
        index: usize,
        loc: u16,
        target: usize,
    },
    #[error("entry {index}: repeat target {target} must match a whole-bar span")]
    RepeatSpanMismatch {
        index: usize,
        loc: u16,
        target: usize,
    },
    #[error("entry {index}: must carry exactly one of notes or repeat")]
    EntryKind { index: usize, loc: u16 },
}

/// Validate one progression's bars, entries, masks and repeat spans.
pub(crate) fn validate_chord_rules(
    bars: u16,
    entries: &[ChordEntry],
) -> Result<(), ChordProgressionError> {
    if !(BARS_MIN..=BARS_MAX).contains(&bars) {
        return Err(ChordProgressionError::BarsOutOfRange(bars));
    }
    if entries.is_empty() {
        return Err(ChordProgressionError::EmptyEntries);
    }
    let progression_end = u32::from(bars) * 16;
    let mut previous: Option<(usize, u16)> = None;
    for (index, entry) in entries.iter().enumerate() {
        if let Some((previous_index, previous_loc)) = previous
            && entry.loc <= previous_loc
        {
            return Err(ChordProgressionError::UnorderedEntries {
                index,
                loc: entry.loc,
                previous_index,
                previous_loc,
            });
        }
        previous = Some((index, entry.loc));
    }
    for (index, entry) in entries.iter().enumerate() {
        if u32::from(entry.loc) >= progression_end {
            return Err(ChordProgressionError::LocOutOfRange {
                index,
                loc: entry.loc,
                bars,
                end: progression_end,
            });
        }
    }
    for (index, entry) in entries.iter().enumerate() {
        match (entry.notes, entry.repeat, entry.base) {
            (Some(mask), None, base) => {
                if !mask.has_required_or_tone() {
                    return Err(ChordProgressionError::MaskWithoutRequiredOrTone { index });
                }
                if let Some(base) = base
                    && let Err(problem) = check_base_cell(&mask, base)
                {
                    return Err(match problem {
                        BaseProblem::OutOfRange => {
                            ChordProgressionError::BaseOutOfRange { index, base }
                        }
                        BaseProblem::NotOnChordTone => {
                            ChordProgressionError::InvalidBase { index, base }
                        }
                    });
                }
            }
            (None, Some(target), None) => {
                if target >= index {
                    return Err(ChordProgressionError::RepeatNotEarlier {
                        index,
                        loc: entry.loc,
                        target,
                    });
                }
                let source = &entries[target];
                let span = next_loc(entries, index, progression_end) - entry.loc;
                let source_span = next_loc(entries, target, progression_end) - source.loc;
                if !entry.loc.is_multiple_of(16)
                    || !source.loc.is_multiple_of(16)
                    || span != source_span
                    || !span.is_multiple_of(16)
                {
                    return Err(ChordProgressionError::RepeatSpanMismatch {
                        index,
                        loc: entry.loc,
                        target,
                    });
                }
            }
            _ => {
                return Err(ChordProgressionError::EntryKind {
                    index,
                    loc: entry.loc,
                });
            }
        }
    }
    Ok(())
}

/// Validate one chord progression, including repeat span geometry.
pub(crate) fn check_chord(chord: &Chord) -> Result<(), ValidationError> {
    let context = format!("chord {}", chord.id);
    match validate_chord_rules(chord.bars, &chord.entries) {
        Ok(()) => Ok(()),
        Err(error) => Err(match error {
            ChordProgressionError::BarsOutOfRange(bars) => ValidationError::OutOfRange {
                context,
                field: "bars",
                value: i64::from(bars),
                allowed: "1..=256",
            },
            ChordProgressionError::EmptyEntries => ValidationError::EmptyField {
                context,
                field: "entries",
            },
            ChordProgressionError::UnorderedEntries { .. } => {
                ValidationError::UnsortedChordEntries { context }
            }
            ChordProgressionError::LocOutOfRange { loc, bars, .. } => {
                ValidationError::ChordEntryLoc { context, loc, bars }
            }
            ChordProgressionError::MaskWithoutRequiredOrTone { .. } => {
                ValidationError::MaskWithoutRequiredTone {
                    context,
                    field: "notes",
                }
            }
            ChordProgressionError::BaseOutOfRange { base, .. } => ValidationError::OutOfRange {
                context,
                field: "base",
                value: i64::from(base),
                allowed: "0..=11",
            },
            ChordProgressionError::InvalidBase { base, .. } => ValidationError::InvalidChordBase {
                context,
                field: "base",
                base,
            },
            ChordProgressionError::RepeatNotEarlier { loc, target, .. } => {
                ValidationError::ChordRepeatOrder {
                    context,
                    loc,
                    target,
                }
            }
            ChordProgressionError::RepeatSpanMismatch { loc, target, .. } => {
                ValidationError::ChordRepeatSpan {
                    context,
                    loc,
                    target,
                }
            }
            ChordProgressionError::EntryKind { loc, .. } => {
                ValidationError::ChordEntryKind { context, loc }
            }
        }),
    }
}

fn next_loc(entries: &[ChordEntry], index: usize, progression_end: u32) -> u16 {
    entries[index + 1..]
        .first()
        .map_or(progression_end as u16, |entry| entry.loc)
}

enum BaseProblem {
    OutOfRange,
    NotOnChordTone,
}

fn check_base_cell(mask: &ChordMask, base: u8) -> Result<(), BaseProblem> {
    if base > 11 {
        return Err(BaseProblem::OutOfRange);
    }
    if !mask.base_fits(base) {
        return Err(BaseProblem::NotOnChordTone);
    }
    Ok(())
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
    match check_base_cell(mask, base) {
        Ok(()) => Ok(()),
        Err(BaseProblem::OutOfRange) => Err(ValidationError::OutOfRange {
            context: context.to_owned(),
            field,
            value: i64::from(base),
            allowed: "0..=11",
        }),
        Err(BaseProblem::NotOnChordTone) => Err(ValidationError::InvalidChordBase {
            context: context.to_owned(),
            field,
            base,
        }),
    }
}
