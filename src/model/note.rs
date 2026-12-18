//! Notes, lanes and the 16-step pattern row.
//!
//! Every lane object always carries a `note`. The serialized form is the union the file
//! format defines: `null` (hold), `-1` (rest), a number `0..=59`, or a drum key string
//! `":1"`..`":f"`. Control fields (`tone`, `volume`, `gate`) are omitted while inherited.

use std::fmt;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Lowest addressable pitch.
pub const NOTE_MIN: u8 = 0;
/// Highest addressable pitch.
pub const NOTE_MAX: u8 = 59;

/// Step-note denominators a step may override to.
pub const STEP_DENOMINATORS: [u8; 7] = [4, 6, 8, 12, 16, 24, 48];

/// Raw song tempos the generator accepts for the song default.
pub const SONG_SPEEDS: [u16; 8] = [360, 312, 276, 240, 216, 192, 168, 156];

/// Raw tempo range for a step override (the tracker's BPM control is a clamped ±8 range).
pub const STEP_SPEED_MIN: u16 = 120;
/// See [`STEP_SPEED_MIN`].
pub const STEP_SPEED_MAX: u16 = 432;

/// Whole BPM for a raw speed: `28800 / speed`, and `0` for a zero speed.
///
/// Zero is an explicit sentinel for an invalid raw speed; validated song and
/// preset speeds are never zero. Every BPM surface (display and API) uses this
/// rule so a transient zero form value cannot display a bogus tempo.
pub fn bpm(speed: u16) -> u16 {
    28800u16.checked_div(speed).unwrap_or(0)
}

/// Sharp-spelled note names for the twelve pitch classes, displayed uppercase.
const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Sharp-spelled note names for the twelve pitch classes, used by the tracker's
/// lowercase serialized note stream.
const LOWERCASE_NOTE_NAMES: [&str; 12] = [
    "c", "c#", "d", "d#", "e", "f", "f#", "g", "g#", "a", "a#", "b",
];

/// The uppercase sharp-spelled pitch-class name of `note`, e.g. `C#`.
pub fn pitch_class_name(note: u8) -> &'static str {
    NOTE_NAMES[usize::from(note % 12)]
}

/// A pitch as an uppercase note name with its octave, e.g. `C#4`.
pub fn note_name(note: u8) -> String {
    format!("{}{}", pitch_class_name(note), note / 12)
}

/// The lowercase sharp-spelled pitch-class name used by the tracker's note
/// stream, e.g. `c#`.
pub fn lowercase_pitch_class_name(note: u8) -> &'static str {
    LOWERCASE_NOTE_NAMES[usize::from(note % 12)]
}

const HEX_DIGITS: [char; 16] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f',
];

/// A hex drum key in `1..=15`, written `":1"`..`":f"` in JSON and displayed uppercase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DrumKey(u8);

impl DrumKey {
    /// Build a key, rejecting `0` and anything above `15` (the key is one hex digit).
    pub fn new(value: u8) -> Option<Self> {
        (1..=15).contains(&value).then_some(Self(value))
    }

    /// Parse the JSON spelling `":<hex>"`.
    pub fn parse(text: &str) -> Option<Self> {
        let digit = text.strip_prefix(':')?;
        if digit.len() != 1 {
            return None;
        }
        Self::new(u8::from_str_radix(digit, 16).ok()?)
    }

    /// The numeric key `1..=15`.
    pub fn get(self) -> u8 {
        self.0
    }

    /// The JSON spelling, e.g. `":a"`.
    pub fn json(self) -> String {
        format!(":{}", HEX_DIGITS[usize::from(self.0)])
    }

    /// The label every surface shows, e.g. `'A'`.
    pub fn label(self) -> char {
        HEX_DIGITS[usize::from(self.0)].to_ascii_uppercase()
    }
}

impl Serialize for DrumKey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.json())
    }
}

impl<'de> Deserialize<'de> for DrumKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text)
            .ok_or_else(|| de::Error::custom(format!("{text:?} is not a drum key like \":1\"")))
    }
}

/// The note cell of a lane object.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum LaneNote {
    /// `null`: continue the previous note.
    #[default]
    Hold,
    /// `-1`: stop the previous note.
    Rest,
    /// A pitch `0..=59`.
    Pitch(u8),
    /// A drum key `1..=15`.
    DrumKey(DrumKey),
}

impl LaneNote {
    /// The pitch, when this cell is a pitched note.
    pub fn pitch(self) -> Option<u8> {
        match self {
            Self::Pitch(note) => Some(note),
            _ => None,
        }
    }

    /// The drum key, when this cell addresses an instrument.
    pub fn drum_key(self) -> Option<DrumKey> {
        match self {
            Self::DrumKey(key) => Some(key),
            _ => None,
        }
    }
}

impl Serialize for LaneNote {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Hold => serializer.serialize_unit(),
            Self::Rest => serializer.serialize_i8(-1),
            Self::Pitch(note) => serializer.serialize_u8(*note),
            Self::DrumKey(key) => key.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for LaneNote {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct LaneNoteVisitor;

        impl Visitor<'_> for LaneNoteVisitor {
            type Value = LaneNote;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("null, -1, a pitch 0..=59 or a drum key \":1\"..\":f\"")
            }

            fn visit_unit<E: de::Error>(self) -> Result<LaneNote, E> {
                Ok(LaneNote::Hold)
            }

            fn visit_none<E: de::Error>(self) -> Result<LaneNote, E> {
                Ok(LaneNote::Hold)
            }

            fn visit_i64<E: de::Error>(self, value: i64) -> Result<LaneNote, E> {
                match value {
                    -1 => Ok(LaneNote::Rest),
                    value if (i64::from(NOTE_MIN)..=i64::from(NOTE_MAX)).contains(&value) => {
                        Ok(LaneNote::Pitch(value as u8))
                    }
                    other => Err(E::custom(format!("{other} is not a lane note"))),
                }
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> Result<LaneNote, E> {
                let signed = i64::try_from(value)
                    .map_err(|_| E::custom(format!("{value} is not a lane note")))?;
                self.visit_i64(signed)
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<LaneNote, E> {
                DrumKey::parse(value)
                    .map(LaneNote::DrumKey)
                    .ok_or_else(|| E::custom(format!("{value:?} is not a drum key like \":1\"")))
            }
        }

        deserializer.deserialize_any(LaneNoteVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lane_note_spelling_round_trips() {
        for (json, expected) in [
            ("null", LaneNote::Hold),
            ("-1", LaneNote::Rest),
            ("0", LaneNote::Pitch(0)),
            ("59", LaneNote::Pitch(59)),
            ("\":1\"", LaneNote::DrumKey(DrumKey::new(1).unwrap())),
            ("\":f\"", LaneNote::DrumKey(DrumKey::new(15).unwrap())),
        ] {
            let parsed: LaneNote = serde_json::from_str(json).unwrap();
            assert_eq!(parsed, expected, "{json}");
            assert_eq!(serde_json::to_string(&expected).unwrap(), json);
        }
    }

    #[test]
    fn out_of_range_notes_and_keys_are_rejected() {
        for json in ["60", "-2", "\":0\"", "\":10\"", "\"1\"", "true"] {
            assert!(serde_json::from_str::<LaneNote>(json).is_err(), "{json}");
        }
    }

    #[test]
    fn drum_key_labels_are_uppercase_hex() {
        assert_eq!(DrumKey::new(1).unwrap().label(), '1');
        assert_eq!(DrumKey::new(10).unwrap().label(), 'A');
        assert_eq!(DrumKey::new(15).unwrap().label(), 'F');
        assert_eq!(DrumKey::new(15).unwrap().json(), ":f");
        assert!(DrumKey::new(0).is_none());
        assert!(DrumKey::new(16).is_none());
    }
}
