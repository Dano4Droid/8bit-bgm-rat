//! Notes, lanes and the 16-step pattern row.
//!
//! Every lane object always carries a `note`. The serialized form is the union the file
//! format defines: `null` (hold), `-1` (rest), a number `0..=59`, or a drum key string
//! `":1"`..`":f"`. Control fields (`tone`, `volume`, `gate`) are omitted while inherited.

use std::fmt;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::ids::ToneId;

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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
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

/// One of the five named lanes of a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lane {
    Melody,
    Bass,
    Sub,
    Drums,
    Reverb,
}

impl Lane {
    /// All five lanes, in their fixed channel order.
    pub const ALL: [Self; 5] = [
        Self::Melody,
        Self::Bass,
        Self::Sub,
        Self::Drums,
        Self::Reverb,
    ];

    /// Stable lowercase name used by validation messages.
    pub fn name(self) -> &'static str {
        match self {
            Self::Melody => "melody",
            Self::Bass => "bass",
            Self::Sub => "sub",
            Self::Drums => "drums",
            Self::Reverb => "reverb",
        }
    }
}

/// A lane object on one step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaneStep {
    /// Always serialized, `null` for a hold.
    #[serde(default)]
    pub note: LaneNote,
    /// `None` inherits the previous tone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<ToneId>,
    /// `None` inherits; otherwise `1..=7`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<u8>,
    /// `None` inherits; otherwise `1..=16`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate: Option<u8>,
}

impl LaneStep {
    /// All controls inherited; the note holds.
    pub fn hold() -> Self {
        Self::default()
    }

    /// A pitched note with inherited controls.
    pub fn pitch(note: u8) -> Self {
        Self {
            note: LaneNote::Pitch(note),
            ..Self::default()
        }
    }

    /// A drum hit on `key` with inherited controls.
    pub fn drum(key: DrumKey) -> Self {
        Self {
            note: LaneNote::DrumKey(key),
            ..Self::default()
        }
    }
}

/// A meter as `num/den`; only the nine source meters are legal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Meter {
    pub num: u8,
    pub den: u8,
}

impl Meter {
    /// The 4/4 default a new song starts with.
    pub const COMMON: Self = Self { num: 4, den: 4 };

    /// Whether this is one of the allowed meters.
    pub fn is_valid(self) -> bool {
        matches!(
            (self.num, self.den),
            (1, 8) | (1, 4) | (3, 8) | (2, 4) | (5, 8) | (3, 4) | (7, 8) | (4, 4) | (5, 4)
        )
    }
}

impl Default for Meter {
    fn default() -> Self {
        Self::COMMON
    }
}

/// One of a pattern's 16 rows.
///
/// Tempo overrides (`speed`, `meter`, `step`) persist forward until changed; `None`
/// means inherit. All five lane objects are stored so data survives a layout change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// Raw-tempo override, `120..=432`; `null` inherits.
    #[serde(default)]
    pub speed: Option<u16>,
    /// Meter override; `null` inherits.
    #[serde(default)]
    pub meter: Option<Meter>,
    /// Step-note denominator override; `null` inherits.
    #[serde(default)]
    pub step: Option<u8>,
    pub melody: LaneStep,
    pub bass: LaneStep,
    pub sub: LaneStep,
    pub drums: LaneStep,
    pub reverb: LaneStep,
}

impl Step {
    /// An empty row: every lane holds, every timing field inherits.
    pub fn empty() -> Self {
        Self {
            speed: None,
            meter: None,
            step: None,
            melody: LaneStep::hold(),
            bass: LaneStep::hold(),
            sub: LaneStep::hold(),
            drums: LaneStep::hold(),
            reverb: LaneStep::hold(),
        }
    }

    /// The lane object for `lane`.
    pub fn lane(&self, lane: Lane) -> &LaneStep {
        match lane {
            Lane::Melody => &self.melody,
            Lane::Bass => &self.bass,
            Lane::Sub => &self.sub,
            Lane::Drums => &self.drums,
            Lane::Reverb => &self.reverb,
        }
    }

    /// Mutable lane object for `lane`.
    pub fn lane_mut(&mut self, lane: Lane) -> &mut LaneStep {
        match lane {
            Lane::Melody => &mut self.melody,
            Lane::Bass => &mut self.bass,
            Lane::Sub => &mut self.sub,
            Lane::Drums => &mut self.drums,
            Lane::Reverb => &mut self.reverb,
        }
    }
}

impl Default for Step {
    fn default() -> Self {
        Self::empty()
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
    fn lane_control_fields_are_omitted_while_inherited_but_note_never_is() {
        let lane = LaneStep::hold();
        assert_eq!(serde_json::to_string(&lane).unwrap(), "{\"note\":null}");

        let lane = LaneStep {
            note: LaneNote::Pitch(36),
            tone: Some(0),
            volume: Some(6),
            gate: Some(14),
        };
        assert_eq!(
            serde_json::to_string(&lane).unwrap(),
            "{\"note\":36,\"tone\":0,\"volume\":6,\"gate\":14}"
        );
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

    #[test]
    fn step_serializes_in_canonical_field_order_and_keeps_drum_holds_null() {
        let mut step = Step::empty();
        step.drums = LaneStep::drum(DrumKey::new(1).unwrap());
        let json = serde_json::to_string(&step).unwrap();
        assert_eq!(
            json,
            "{\"speed\":null,\"meter\":null,\"step\":null,\"melody\":{\"note\":null},\
             \"bass\":{\"note\":null},\"sub\":{\"note\":null},\"drums\":{\"note\":\":1\"},\
             \"reverb\":{\"note\":null}}"
        );
        let parsed: Step = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, step);
    }
}
