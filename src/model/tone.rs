//! Library tones: the synth voice a lane references by id.

use std::fmt;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::ids::ToneId;

/// Highest value for attack, decay, release and vibrato.
pub const TONE_TIME_MAX: u8 = 240;
/// Highest sustain level.
pub const TONE_SUSTAIN_MAX: u8 = 100;

/// A tone's waveform, stored as the source's single-letter code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Wave {
    /// `P`: pulse.
    Pulse,
    /// `S`: square.
    Square,
    /// `T`: triangle.
    Triangle,
    /// `N`: noise.
    Noise,
}

impl Wave {
    /// The single-letter JSON spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pulse => "P",
            Self::Square => "S",
            Self::Triangle => "T",
            Self::Noise => "N",
        }
    }

    /// Parse the single-letter spelling.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "P" => Some(Self::Pulse),
            "S" => Some(Self::Square),
            "T" => Some(Self::Triangle),
            "N" => Some(Self::Noise),
            _ => None,
        }
    }
}

impl Serialize for Wave {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Wave {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct WaveVisitor;

        impl Visitor<'_> for WaveVisitor {
            type Value = Wave;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("one of \"P\", \"S\", \"T\", \"N\"")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Wave, E> {
                Wave::parse(value).ok_or_else(|| E::custom(format!("{value:?} is not a wave code")))
            }
        }

        deserializer.deserialize_str(WaveVisitor)
    }
}

/// A library tone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tone {
    pub id: ToneId,
    pub name: String,
    pub wave: Wave,
    pub attack: u8,
    pub decay: u8,
    pub sustain: u8,
    pub release: u8,
    pub vibrato: u8,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_codes_round_trip_and_reject_anything_else() {
        for wave in [Wave::Pulse, Wave::Square, Wave::Triangle, Wave::Noise] {
            let json = serde_json::to_string(&wave).unwrap();
            assert_eq!(serde_json::from_str::<Wave>(&json).unwrap(), wave);
        }
        assert!(serde_json::from_str::<Wave>("\"X\"").is_err());
        assert!(serde_json::from_str::<Wave>("\"p\"").is_err());
    }

    #[test]
    fn tone_fields_keep_canonical_order() {
        let tone = Tone {
            id: 0,
            name: "pure triangle".into(),
            wave: Wave::Triangle,
            attack: 0,
            decay: 0,
            sustain: 100,
            release: 0,
            vibrato: 0,
        };
        assert_eq!(
            serde_json::to_string(&tone).unwrap(),
            "{\"id\":0,\"name\":\"pure triangle\",\"wave\":\"T\",\"attack\":0,\"decay\":0,\
             \"sustain\":100,\"release\":0,\"vibrato\":0}"
        );
    }
}
