//! Channel layout: melody and bass are always active, plus up to two optional lanes.
//!
//! The source generator is an `elif` chain, so `sub` and `reverb` can never be active
//! together. Combined with "at most two optional lanes", exactly six combinations are
//! legal: none, `{reverb}`, `{drums}`, `{sub}`, `{sub, drums}` and `{drums, reverb}`.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::step::Lane;

/// A channel layout as stored on a preset, a generator block or a pattern override.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Layout {
    pub sub: bool,
    pub drums: bool,
    pub reverb: bool,
}

/// Why a layout is not one of the six legal combinations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LayoutError {
    #[error("layout activates both sub and reverb, which the generator cannot produce")]
    SubWithReverb,
    #[error("layout activates {0} optional lanes, at most two are allowed")]
    TooManyOptional(u8),
}

impl Layout {
    /// Melody and bass only.
    pub const NONE: Self = Self {
        sub: false,
        drums: false,
        reverb: false,
    };
    /// Melody, bass and reverb.
    pub const REVERB: Self = Self {
        sub: false,
        drums: false,
        reverb: true,
    };
    /// Melody, bass and drums.
    pub const DRUMS: Self = Self {
        sub: false,
        drums: true,
        reverb: false,
    };
    /// Melody, bass and sub.
    pub const SUB: Self = Self {
        sub: true,
        drums: false,
        reverb: false,
    };
    /// Melody, bass, sub and drums.
    pub const SUB_DRUMS: Self = Self {
        sub: true,
        drums: true,
        reverb: false,
    };
    /// Melody, bass, drums and reverb.
    pub const DRUMS_REVERB: Self = Self {
        sub: false,
        drums: true,
        reverb: true,
    };

    /// Every layout that is legal.
    pub const ALL: [Self; 6] = [
        Self::NONE,
        Self::REVERB,
        Self::DRUMS,
        Self::SUB,
        Self::SUB_DRUMS,
        Self::DRUMS_REVERB,
    ];

    /// Number of optional lanes switched on.
    pub fn optional_count(self) -> u8 {
        u8::from(self.sub) + u8::from(self.drums) + u8::from(self.reverb)
    }

    /// The active optional lanes, in the fixed channel order `sub`, `drums`, `reverb`.
    pub fn optional_lanes(self) -> impl Iterator<Item = Lane> {
        [Lane::Sub, Lane::Drums, Lane::Reverb]
            .into_iter()
            .filter(move |lane| self.is_active(*lane))
    }

    /// Whether `lane` is played under this layout. Melody and bass are always active.
    pub fn is_active(self, lane: Lane) -> bool {
        match lane {
            Lane::Melody | Lane::Bass => true,
            Lane::Sub => self.sub,
            Lane::Drums => self.drums,
            Lane::Reverb => self.reverb,
        }
    }

    /// Channel index of `lane`, or `None` when the layout does not activate it.
    ///
    /// Channel 0 is melody, channel 1 is bass, then the active optional lanes in the
    /// fixed order `sub`, `drums`, `reverb`.
    pub fn channel(self, lane: Lane) -> Option<usize> {
        match lane {
            Lane::Melody => Some(0),
            Lane::Bass => Some(1),
            Lane::Sub if self.sub => Some(2),
            Lane::Drums if self.drums => Some(2 + usize::from(self.sub)),
            Lane::Reverb if self.reverb => {
                Some(2 + usize::from(self.sub) + usize::from(self.drums))
            }
            _ => None,
        }
    }

    /// The four tracker display lanes: melody and bass, active optionals in the
    /// fixed order `sub`, `drums`, `reverb`, then inactive optionals filling the
    /// remaining columns up to four.
    pub fn display_lanes(self) -> [Lane; 4] {
        let mut lanes = Vec::with_capacity(5);
        lanes.push(Lane::Melody);
        lanes.push(Lane::Bass);
        for lane in [Lane::Sub, Lane::Drums, Lane::Reverb] {
            if self.is_active(lane) {
                lanes.push(lane);
            }
        }
        for lane in [Lane::Sub, Lane::Drums, Lane::Reverb] {
            if !self.is_active(lane) && lanes.len() < 4 {
                lanes.push(lane);
            }
        }
        lanes.truncate(4);
        [lanes[0], lanes[1], lanes[2], lanes[3]]
    }

    /// The six legal combinations for a source `instrumentation` index, if it is one.
    pub fn from_instrumentation(index: u8) -> Option<Self> {
        match index {
            0 => Some(Self::REVERB),
            1 => Some(Self::DRUMS),
            2 => Some(Self::SUB),
            3 => Some(Self::SUB_DRUMS),
            4 => Some(Self::DRUMS_REVERB),
            _ => None,
        }
    }

    /// Check the two structural rules: no `sub` + `reverb`, at most two optional lanes.
    pub fn validate(self) -> Result<(), LayoutError> {
        let count = self.optional_count();
        if count > 2 {
            return Err(LayoutError::TooManyOptional(count));
        }
        if self.sub && self.reverb {
            return Err(LayoutError::SubWithReverb);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exactly_six_layouts_are_legal() {
        let legal: Vec<_> = (0u8..=7)
            .map(|bits| Layout {
                sub: bits & 1 != 0,
                drums: bits & 2 != 0,
                reverb: bits & 4 != 0,
            })
            .filter(|layout| layout.validate().is_ok())
            .collect();
        assert_eq!(legal.len(), Layout::ALL.len());
        for layout in Layout::ALL {
            assert!(legal.contains(&layout), "{layout:?} should be legal");
        }
    }

    #[test]
    fn sub_and_reverb_together_is_rejected() {
        assert_eq!(
            Layout {
                sub: true,
                drums: false,
                reverb: true,
            }
            .validate(),
            Err(LayoutError::SubWithReverb)
        );
    }

    #[test]
    fn two_optional_lanes_are_legal_and_three_are_not() {
        assert_eq!(
            Layout {
                sub: true,
                drums: true,
                reverb: true,
            }
            .validate(),
            Err(LayoutError::TooManyOptional(3))
        );
        assert_eq!(
            Layout {
                sub: false,
                drums: true,
                reverb: true,
            }
            .validate(),
            Ok(())
        );
        assert_eq!(
            Layout {
                sub: true,
                drums: true,
                reverb: true,
            }
            .validate(),
            Err(LayoutError::TooManyOptional(3))
        );
    }

    #[test]
    fn channel_indices_follow_the_fixed_order() {
        assert_eq!(Layout::SUB_DRUMS.channel(Lane::Sub), Some(2));
        assert_eq!(Layout::SUB_DRUMS.channel(Lane::Drums), Some(3));
        assert_eq!(Layout::DRUMS_REVERB.channel(Lane::Drums), Some(2));
        assert_eq!(Layout::DRUMS_REVERB.channel(Lane::Reverb), Some(3));
        assert_eq!(Layout::NONE.channel(Lane::Reverb), None);
        assert_eq!(Layout::NONE.channel(Lane::Melody), Some(0));
    }

    #[test]
    fn display_lanes_resolve_fixed_order_to_four_columns() {
        assert_eq!(
            Layout::NONE.display_lanes(),
            [Lane::Melody, Lane::Bass, Lane::Sub, Lane::Drums]
        );
        assert_eq!(
            Layout::REVERB.display_lanes(),
            [Lane::Melody, Lane::Bass, Lane::Reverb, Lane::Sub]
        );
        assert_eq!(
            Layout::DRUMS.display_lanes(),
            [Lane::Melody, Lane::Bass, Lane::Drums, Lane::Sub]
        );
        assert_eq!(
            Layout::SUB.display_lanes(),
            [Lane::Melody, Lane::Bass, Lane::Sub, Lane::Drums]
        );
        assert_eq!(
            Layout::SUB_DRUMS.display_lanes(),
            [Lane::Melody, Lane::Bass, Lane::Sub, Lane::Drums]
        );
        assert_eq!(
            Layout::DRUMS_REVERB.display_lanes(),
            [Lane::Melody, Lane::Bass, Lane::Drums, Lane::Reverb]
        );
    }

    #[test]
    fn source_instrumentation_maps_to_the_five_produced_layouts() {
        let mapped: Vec<_> = (0u8..=4).filter_map(Layout::from_instrumentation).collect();
        assert_eq!(
            mapped,
            vec![
                Layout::REVERB,
                Layout::DRUMS,
                Layout::SUB,
                Layout::SUB_DRUMS,
                Layout::DRUMS_REVERB,
            ]
        );
        assert_eq!(Layout::from_instrumentation(5), None);
    }
}
