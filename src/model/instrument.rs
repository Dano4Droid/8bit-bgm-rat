//! Library instruments: drum voices addressed by a one-hex-digit key.

use serde::{Deserialize, Serialize};

use super::ids::InstrumentId;
use super::tone::Wave;

/// Lowest addressable drum key.
pub const INSTRUMENT_KEY_MIN: u8 = 1;
/// Highest addressable drum key (one hex digit, never `0`).
pub const INSTRUMENT_KEY_MAX: u8 = 15;
/// Highest instrument velocity.
pub const INSTRUMENT_VELOCITY_MAX: u8 = 100;

/// A library instrument.
///
/// `key` is a JSON number `1..=15`; drum-note cells address it with the hex spelling.
/// `notes` is the pitch-sweep sequence and is indexed by the hit's tick number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instrument {
    pub id: InstrumentId,
    pub key: u8,
    pub abbr: String,
    pub name: String,
    pub wave: Wave,
    pub notes: Vec<u8>,
    pub decay: u8,
    pub sustain: u8,
    pub velocity: u8,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instrument() -> Instrument {
        Instrument {
            id: 0,
            key: 1,
            abbr: "BD".into(),
            name: "Bass Drum".into(),
            wave: Wave::Noise,
            notes: vec![36, 24],
            decay: 8,
            sustain: 0,
            velocity: 100,
        }
    }

    #[test]
    fn instrument_serializes_key_as_a_number() {
        assert_eq!(
            serde_json::to_string(&instrument()).unwrap(),
            "{\"id\":0,\"key\":1,\"abbr\":\"BD\",\"name\":\"Bass Drum\",\"wave\":\"N\",\
             \"notes\":[36,24],\"decay\":8,\"sustain\":0,\"velocity\":100}"
        );
    }
}
