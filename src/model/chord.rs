//! Chord progressions, chord masks and the per-pattern chord context.
//!
//! A `notes` mask is 12 cells, one per semitone above the chord's base octave. The digit
//! is a role, not a pitch class: `0` unused, `1` required, `2` root, `3` tone, `9`
//! extension. The in-memory form is [`ChordMask`]; the 12-character string is produced
//! only by the serializer.

use std::fmt;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;

use super::ids::ChordId;

/// Number of semitone cells in a chord mask, and the width of its JSON string.
pub const CHORD_MASK_LEN: usize = 12;

/// The role a mask cell plays in the chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    /// `0`: not part of the chord.
    Unused,
    /// `1`: required chord tone.
    Required,
    /// `2`: root / bass note.
    Root,
    /// `3`: chord tone.
    Tone,
    /// `9`: non-essential extension.
    Extension,
}

impl Role {
    fn from_digit(digit: char) -> Option<Self> {
        match digit {
            '0' => Some(Self::Unused),
            '1' => Some(Self::Required),
            '2' => Some(Self::Root),
            '3' => Some(Self::Tone),
            '9' => Some(Self::Extension),
            _ => None,
        }
    }

    fn digit(self) -> char {
        match self {
            Self::Unused => '0',
            Self::Required => '1',
            Self::Root => '2',
            Self::Tone => '3',
            Self::Extension => '9',
        }
    }

    /// A cell that may carry an explicit `base`: `Required`, `Root` or `Tone`.
    pub fn is_chord_tone(self) -> bool {
        matches!(self, Self::Required | Self::Root | Self::Tone)
    }
}

/// Why a 12-character mask string could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MaskParseError {
    #[error("chord mask must be exactly {CHORD_MASK_LEN} cells, found {0}")]
    Length(usize),
    #[error("chord mask cell {0:?} is not one of 0, 1, 2, 3, 9")]
    Digit(char),
}

/// A parsed 12-cell chord mask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChordMask {
    roles: [Role; CHORD_MASK_LEN],
}

impl ChordMask {
    /// Parse the 12-character JSON spelling.
    pub fn parse(text: &str) -> Result<Self, MaskParseError> {
        let chars: Vec<char> = text.chars().collect();
        if chars.len() != CHORD_MASK_LEN {
            return Err(MaskParseError::Length(chars.len()));
        }
        let mut roles = [Role::Unused; CHORD_MASK_LEN];
        for (role, digit) in roles.iter_mut().zip(chars) {
            *role = Role::from_digit(digit).ok_or(MaskParseError::Digit(digit))?;
        }
        Ok(Self { roles })
    }

    /// The 12-character JSON spelling.
    pub fn as_string(self) -> String {
        self.roles.iter().map(|role| role.digit()).collect()
    }

    /// The role of the cell `index` semitones above the base octave.
    pub fn role(self, index: u8) -> Option<Role> {
        self.roles.get(usize::from(index)).copied()
    }

    /// Every role, low semitone first.
    pub fn roles(self) -> [Role; CHORD_MASK_LEN] {
        self.roles
    }

    /// Whether the mask has a `1` or `3` cell, which keeps the generator's loops finite.
    pub fn has_required_or_tone(self) -> bool {
        self.roles
            .iter()
            .any(|role| matches!(role, Role::Required | Role::Tone))
    }

    /// The root implied by the mask: the last `Root` cell, or `0` when there is none.
    pub fn derived_root(self) -> u8 {
        self.roles
            .iter()
            .rposition(|role| *role == Role::Root)
            .map_or(0, |index| index as u8)
    }

    /// The root the progression entry asks for: explicit `base` when present.
    pub fn root(self, base: Option<u8>) -> u8 {
        base.unwrap_or_else(|| self.derived_root())
    }

    /// Whether `base` may be attached to this mask.
    pub fn base_fits(self, base: u8) -> bool {
        self.role(base).is_some_and(Role::is_chord_tone)
    }

    /// Whether more than three cells are `1`, `2` or `3` (the source's `no_root`).
    pub fn no_root(self) -> bool {
        self.roles
            .iter()
            .filter(|role| matches!(role, Role::Required | Role::Root | Role::Tone))
            .count()
            > 3
    }
}

impl Serialize for ChordMask {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.as_string())
    }
}

impl<'de> Deserialize<'de> for ChordMask {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct MaskVisitor;

        impl Visitor<'_> for MaskVisitor {
            type Value = ChordMask;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a 12-cell chord mask of 0, 1, 2, 3 and 9 digits")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<ChordMask, E> {
                ChordMask::parse(value).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(MaskVisitor)
    }
}

/// One entry of a chord progression.
///
/// Exactly one of `notes` and `repeat` is set; a `repeat` inherits the target's mask and
/// base, so it never carries a `base` of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChordEntry {
    pub loc: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<ChordMask>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<u8>,
}

impl ChordEntry {
    /// A `notes` entry.
    pub fn notes(loc: u16, mask: ChordMask, base: Option<u8>) -> Self {
        Self {
            loc,
            notes: Some(mask),
            repeat: None,
            base,
        }
    }

    /// A `repeat` entry pointing at an earlier entry of the same progression.
    pub fn repeat(loc: u16, target: usize) -> Self {
        Self {
            loc,
            notes: None,
            repeat: Some(target),
            base: None,
        }
    }
}

/// A chord progression in the library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    pub id: ChordId,
    pub name: String,
    /// Progression length in bars, `1..=256`.
    pub bars: u16,
    pub entries: Vec<ChordEntry>,
}

/// The one-bar chord context stored on a pattern.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChordSpan {
    /// Step inside the bar, `0..=15`.
    pub loc: u8,
    pub notes: ChordMask,
    /// Root override copied from the progression entry that produced this span.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<u8>,
}

impl ChordSpan {
    /// A span with no explicit base.
    pub fn new(loc: u8, notes: ChordMask) -> Self {
        Self {
            loc,
            notes,
            base: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_parses_and_serializes_the_same_twelve_cells() {
        let mask = ChordMask::parse("209019030909").unwrap();
        assert_eq!(mask.as_string(), "209019030909");
        assert_eq!(mask.derived_root(), 0);
        assert_eq!(ChordMask::parse("200000000002").unwrap().derived_root(), 11);
        assert!(mask.has_required_or_tone());
        assert_eq!(mask.role(0), Some(Role::Root));
        assert_eq!(mask.role(2), Some(Role::Extension));
        assert!(mask.base_fits(0));
        assert!(!mask.base_fits(2));
        assert!(!mask.no_root());

        let json = serde_json::to_string(&mask).unwrap();
        assert_eq!(json, "\"209019030909\"");
        assert_eq!(serde_json::from_str::<ChordMask>(&json).unwrap(), mask);
    }

    #[test]
    fn malformed_masks_fail_at_parse_time() {
        assert_eq!(
            ChordMask::parse("209").unwrap_err(),
            MaskParseError::Length(3)
        );
        assert_eq!(
            ChordMask::parse("20901903090x").unwrap_err(),
            MaskParseError::Digit('x')
        );
    }

    #[test]
    fn no_root_is_more_than_three_chord_tones() {
        assert!(ChordMask::parse("111100000000").unwrap().no_root());
        assert!(!ChordMask::parse("111000000000").unwrap().no_root());
    }

    #[test]
    fn chord_entry_kinds_serialize_exactly_one_payload_key() {
        let mask = ChordMask::parse("209019030909").unwrap();
        let notes = serde_json::to_string(&ChordEntry::notes(0, mask, None)).unwrap();
        assert_eq!(notes, "{\"loc\":0,\"notes\":\"209019030909\"}");
        let repeat = serde_json::to_string(&ChordEntry::repeat(16, 0)).unwrap();
        assert_eq!(repeat, "{\"loc\":16,\"repeat\":0}");
    }

    #[test]
    fn chord_span_carries_loc_mask_and_optional_base_in_that_order() {
        let mask = ChordMask::parse("209019030909").unwrap();
        let span = ChordSpan {
            loc: 8,
            notes: mask,
            base: Some(0),
        };
        assert_eq!(
            serde_json::to_string(&span).unwrap(),
            "{\"loc\":8,\"notes\":\"209019030909\",\"base\":0}"
        );
    }
}
