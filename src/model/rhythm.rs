//! Library rhythms: 16 three-way cells used to sample melody onsets.
//!
//! `0` is an onset, `null` a hold and `-1` a rest. Eleven built-in rhythms use rests, so
//! the cell is a three-way enum rather than `Option<()>`.

use std::fmt;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::ids::RhythmId;

/// Number of cells in a rhythm.
pub const RHYTHM_STEPS: usize = 16;

/// One rhythm cell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum RhythmCell {
    /// `null`: sustain the previous onset.
    #[default]
    Hold,
    /// `0`: an onset.
    Onset,
    /// `-1`: a rest.
    Rest,
}

impl Serialize for RhythmCell {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Hold => serializer.serialize_unit(),
            Self::Onset => serializer.serialize_i8(0),
            Self::Rest => serializer.serialize_i8(-1),
        }
    }
}

impl<'de> Deserialize<'de> for RhythmCell {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct CellVisitor;

        impl Visitor<'_> for CellVisitor {
            type Value = RhythmCell;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("null, 0 (onset) or -1 (rest)")
            }

            fn visit_unit<E: de::Error>(self) -> Result<RhythmCell, E> {
                Ok(RhythmCell::Hold)
            }

            fn visit_none<E: de::Error>(self) -> Result<RhythmCell, E> {
                Ok(RhythmCell::Hold)
            }

            fn visit_i64<E: de::Error>(self, value: i64) -> Result<RhythmCell, E> {
                match value {
                    0 => Ok(RhythmCell::Onset),
                    -1 => Ok(RhythmCell::Rest),
                    other => Err(E::custom(format!("{other} is not a rhythm cell"))),
                }
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> Result<RhythmCell, E> {
                match value {
                    0 => Ok(RhythmCell::Onset),
                    other => Err(E::custom(format!("{other} is not a rhythm cell"))),
                }
            }
        }

        deserializer.deserialize_any(CellVisitor)
    }
}

/// A library rhythm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rhythm {
    pub id: RhythmId,
    pub name: String,
    pub steps: [RhythmCell; RHYTHM_STEPS],
}

impl Rhythm {
    /// Whether the rhythm can start a redraw loop (its first cell is an onset).
    pub fn starts_with_onset(&self) -> bool {
        self.steps[0] == RhythmCell::Onset
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rhythm_cells_round_trip_all_three_values() {
        let mut steps = [RhythmCell::Hold; RHYTHM_STEPS];
        steps[0] = RhythmCell::Onset;
        steps[1] = RhythmCell::Rest;
        let rhythm = Rhythm {
            id: 0,
            name: "Rhythm 1".into(),
            steps,
        };
        let json = serde_json::to_string(&rhythm).unwrap();
        assert!(json.contains("\"steps\":[0,-1,null,null"));
        assert_eq!(serde_json::from_str::<Rhythm>(&json).unwrap(), rhythm);
        assert!(rhythm.starts_with_onset());
    }

    #[test]
    fn unknown_cells_are_rejected() {
        for json in ["1", "-2", "true"] {
            assert!(serde_json::from_str::<RhythmCell>(json).is_err(), "{json}");
        }
    }
}
