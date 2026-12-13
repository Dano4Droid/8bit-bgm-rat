//! Lanes, lane objects, meters and the 16-step pattern row.
//!
//! Every lane object always carries a `note`; `tone`, `volume` and `gate` are omitted
//! while inherited. Tempo overrides are written as `null` while inherited.

use serde::{Deserialize, Serialize};

use super::ids::ToneId;
use super::note::{DrumKey, LaneNote};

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

    /// Every allowed meter, in the source UI's cycle order.
    pub const ALL: [Self; 9] = [
        Self { num: 1, den: 8 },
        Self { num: 1, den: 4 },
        Self { num: 3, den: 8 },
        Self { num: 2, den: 4 },
        Self { num: 5, den: 8 },
        Self { num: 3, den: 4 },
        Self { num: 7, den: 8 },
        Self { num: 4, den: 4 },
        Self { num: 5, den: 4 },
    ];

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
