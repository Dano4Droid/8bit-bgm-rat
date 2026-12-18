//! Pure validation over the document model.
//!
//! Every check is a function over an in-memory document; nothing here touches the disk
//! or mutates state. The storage layer parses, validates, and only then swaps app state,
//! so an invalid file leaves the previous state untouched.

mod chord;
mod generator;
mod library;
mod song;
mod step;

pub(crate) use chord::{check_base, check_chord, validate_chord_rules};
pub(crate) use generator::{
    GeneratorRanges, GeneratorRefs, check_bars, check_bass_quantize, check_density,
    check_generator_ranges, check_generator_references, check_lowest_note,
    check_regeneration_references, check_transpose,
};
pub(crate) use step::check_step;

pub use library::validate_library;
pub use song::{validate_song, validate_template};

use thiserror::Error;

use super::layout::Layout;
use super::note::{SONG_SPEEDS, STEP_DENOMINATORS, STEP_SPEED_MAX, STEP_SPEED_MIN};
use super::step::Meter;

/// Why a document is not a legal song or template.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ValidationError {
    #[error("expected format {expected:?}, found {found:?}")]
    Format {
        found: String,
        expected: &'static str,
    },
    #[error("unsupported document version {found}")]
    Version { found: u32 },
    #[error("duplicate {kind} id {id}")]
    DuplicateId { kind: &'static str, id: u32 },
    #[error("duplicate pattern id {id}")]
    DuplicatePatternId { id: u64 },
    #[error("duplicate instrument key {key}")]
    DuplicateInstrumentKey { key: u8 },
    #[error("{context}.{field} = {value} is not allowed (allowed: {allowed})")]
    OutOfRange {
        context: String,
        field: &'static str,
        value: i64,
        allowed: &'static str,
    },
    #[error("{context}.{field} must not be empty")]
    EmptyField {
        context: String,
        field: &'static str,
    },
    #[error("{context} sets both sub and reverb")]
    LayoutSubWithReverb { context: String },
    #[error("{context} activates more than two optional lanes")]
    LayoutTooManyLanes { context: String },
    #[error("{context} references missing {kind} id {id}")]
    MissingReference {
        context: String,
        kind: &'static str,
        id: u32,
    },
    #[error("{context} uses drum key {key} but no instrument has that key")]
    MissingDrumKey { context: String, key: u8 },
    #[error("the library has no rhythm that starts with an onset")]
    NoRhythmOnset,
    #[error("{context}.{field} must be exactly {expected} steps, found {found}")]
    WrongStepCount {
        context: String,
        field: &'static str,
        expected: usize,
        found: usize,
    },
    #[error("{context}.{field} has no 1 or 3 cell")]
    MaskWithoutRequiredTone {
        context: String,
        field: &'static str,
    },
    #[error("{context}.{field} base {base} does not land on a 1, 2 or 3 cell")]
    InvalidChordBase {
        context: String,
        field: &'static str,
        base: u8,
    },
    #[error("{context} chord entries are not sorted and unique by loc")]
    UnsortedChordEntries { context: String },
    #[error("{context}.chord_spans must start at loc 0 when non-empty")]
    ChordSpansStart { context: String },
    #[error("{context}.chord_spans loc {loc} is outside 0..=15")]
    ChordSpanLoc { context: String, loc: u8 },
    #[error("{context}.chord_spans must be sorted and unique by loc")]
    ChordSpansSorted { context: String },
    #[error("{context} references missing pattern id {id}")]
    MissingPatternReference { context: String, id: u64 },
    #[error("{context} chord entry loc {loc} is outside the progression's {bars} bars")]
    ChordEntryLoc {
        context: String,
        loc: u16,
        bars: u16,
    },
    #[error("{context} chord entry at loc {loc} must carry exactly one of notes or repeat")]
    ChordEntryKind { context: String, loc: u16 },
    #[error("{context} chord repeat at loc {loc} points at entry {target}, which is not earlier")]
    ChordRepeatOrder {
        context: String,
        loc: u16,
        target: usize,
    },
    #[error(
        "{context} chord repeat at loc {loc} is not a whole-bar span matching entry {target}'s"
    )]
    ChordRepeatSpan {
        context: String,
        loc: u16,
        target: usize,
    },
}

/// Fail on the first missing library reference in an explicit ordered list.
pub(crate) fn check_references(
    context: &str,
    references: impl IntoIterator<Item = (&'static str, u32, bool)>,
) -> Result<(), ValidationError> {
    for (kind, id, present) in references {
        if !present {
            return Err(ValidationError::MissingReference {
                context: context.to_owned(),
                kind,
                id,
            });
        }
    }
    Ok(())
}

/// Format and version check shared by songs and templates.
pub(crate) fn check_header(
    format: &str,
    expected: &'static str,
    version: u32,
) -> Result<(), ValidationError> {
    if format != expected {
        return Err(ValidationError::Format {
            found: format.to_owned(),
            expected,
        });
    }
    if version != super::song::FORMAT_VERSION {
        return Err(ValidationError::Version { found: version });
    }
    Ok(())
}

pub(crate) fn ensure_unique_ids(
    kind: &'static str,
    ids: impl Iterator<Item = u32>,
) -> Result<(), ValidationError> {
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(ValidationError::DuplicateId { kind, id });
        }
    }
    Ok(())
}

pub(crate) fn check_layout(context: &str, layout: Layout) -> Result<(), ValidationError> {
    match layout.validate() {
        Ok(()) => Ok(()),
        Err(super::layout::LayoutError::SubWithReverb) => {
            Err(ValidationError::LayoutSubWithReverb {
                context: context.to_owned(),
            })
        }
        Err(super::layout::LayoutError::TooManyOptional(_)) => {
            Err(ValidationError::LayoutTooManyLanes {
                context: context.to_owned(),
            })
        }
    }
}

pub(crate) fn check_speed(context: &str, speed: u16) -> Result<(), ValidationError> {
    if SONG_SPEEDS.contains(&speed) {
        Ok(())
    } else {
        Err(ValidationError::OutOfRange {
            context: context.to_owned(),
            field: "speed",
            value: i64::from(speed),
            allowed: "one of 360, 312, 276, 240, 216, 192, 168, 156",
        })
    }
}

pub(crate) fn check_step_speed(context: &str, speed: u16) -> Result<(), ValidationError> {
    if (STEP_SPEED_MIN..=STEP_SPEED_MAX).contains(&speed) {
        Ok(())
    } else {
        Err(ValidationError::OutOfRange {
            context: context.to_owned(),
            field: "speed",
            value: i64::from(speed),
            allowed: "120..=432",
        })
    }
}

pub(crate) fn check_meter(context: &str, meter: Meter) -> Result<(), ValidationError> {
    if meter.is_valid() {
        Ok(())
    } else {
        Err(ValidationError::OutOfRange {
            context: context.to_owned(),
            field: "meter",
            value: i64::from(meter.num) * 100 + i64::from(meter.den),
            allowed: "1/8, 1/4, 3/8, 2/4, 5/8, 3/4, 7/8, 4/4, 5/4",
        })
    }
}

pub(crate) fn check_step_denominator(
    context: &str,
    denominator: u8,
) -> Result<(), ValidationError> {
    if STEP_DENOMINATORS.contains(&denominator) {
        Ok(())
    } else {
        Err(ValidationError::OutOfRange {
            context: context.to_owned(),
            field: "step",
            value: i64::from(denominator),
            allowed: "4, 6, 8, 12, 16, 24, 48",
        })
    }
}
