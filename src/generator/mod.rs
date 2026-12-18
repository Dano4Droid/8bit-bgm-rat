//! Faithful Rust port of the source `generator.py`, generalized to 1..=256 bars.
//!
//! The Python control flow is the contract: every draw site keeps its guard and its
//! position in the stream. The only deliberate divergences are the ones the spec names
//! (bounded loops, the clamped bass note, `repeat` span copying and N-bar tiling).
//! Generation is pure: on error the inputs are untouched.

mod accompaniment;
mod chords;
mod engine;
mod freeze;
mod melody;
mod one_bar;
mod rhythm;
mod song;
mod spans;
mod steps;
mod sub;

#[cfg(test)]
mod tests;

use thiserror::Error;

use crate::model::ids::{BassId, ChordId, DrumId};
use crate::model::layout::LayoutError;
use crate::model::song::{BARS_MAX, BARS_MIN, GeneratorParams, Pattern, SongGenerator};
use crate::model::step::Meter;

pub use accompaniment::preview_bass_note;
pub use freeze::{
    FreezeError, FreezeSet, FreezeToken, freeze_for_pattern, freeze_from_value, parse_freeze_token,
    parse_freeze_value, resolve_freeze,
};
pub use one_bar::{
    RegenerationInput, generate_pattern, rebuild_accompaniment, regenerate_bar, regenerate_pattern,
};
pub use song::{GeneratedSong, generate_song};

/// The spec's seed rule for a regeneration: `Ctrl+R` adds one to the pattern's origin
/// seed, `Ctrl+Shift+R` reuses it. A pattern without an origin starts from the song
/// generator's seed.
pub fn next_seed(pattern: &Pattern, keep: bool, generator_seed: u64) -> u64 {
    let base = pattern
        .origin
        .as_ref()
        .map_or(generator_seed, |origin| origin.seed);
    if keep { base } else { base.wrapping_add(1) }
}

/// Highest bass root the source's `base_highest_note` parameter allows.
pub(crate) const BASE_HIGHEST_NOTE: i32 = 26;
/// Source's sub-lane offset added to the melody's lowest note.
pub(crate) const SUBMELODY_DIFF: i16 = 0;
/// Seed step used to derive each bar's origin seed from the song seed.
pub(crate) const ORIGIN_SEED_STEP: u64 = 0x9E37_79B9_7F4A_7C15;

/// The committed timing values the UI writes after a generation.
///
/// `beat` and `tick` are the source row fields: `beat = num * 48 / den` and
/// `tick = 48 / step_den`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timing {
    pub speed: u16,
    pub meter: Meter,
    pub step: u8,
}

impl Timing {
    /// Meter numerator scaled to the source's 48-tick bar.
    pub fn beat(self) -> u16 {
        u16::from(self.meter.num) * 48 / u16::from(self.meter.den)
    }

    /// Ticks per step, from the step-note denominator.
    pub fn tick(self) -> u8 {
        48 / self.step
    }
}

impl From<&SongGenerator> for Timing {
    fn from(generator: &SongGenerator) -> Self {
        Self {
            speed: generator.speed,
            meter: generator.meter,
            step: generator.step,
        }
    }
}

impl From<&GeneratorParams> for Timing {
    fn from(params: &GeneratorParams) -> Self {
        Self {
            speed: params.speed,
            meter: params.meter,
            step: params.step,
        }
    }
}

/// Why a generation could not complete. Every variant leaves the song data untouched.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GeneratorError {
    #[error("the song library has no tones")]
    NoTone,
    #[error("chord progression {0} is not in the library")]
    NoChord(ChordId),
    #[error("bass pattern {0} is not in the library")]
    NoBass(BassId),
    #[error("drum pattern {0} is not in the library")]
    NoDrums(DrumId),
    #[error("chord progression {0} has no entry {1}")]
    NoEntry(ChordId, usize),
    #[error("chord progression has no entries")]
    EmptyProgression,
    #[error("generation length {0} bars is outside {BARS_MIN}..={BARS_MAX}")]
    Bars(u16),
    #[error("chord {chord} has no eligible melody note")]
    NoChordNotes { chord: String },
    #[error("no bass note for chord {chord} at bar {bar} degree {degree}")]
    NoValidBass { chord: String, bar: u16, degree: u8 },
    #[error("no usable rhythm in the library")]
    NoValidRhythm,
    #[error("melody failed chord-tone validation after {0} attempts")]
    NoValidMelody(usize),
    #[error("the pattern has no melody to keep")]
    NoMelody,
    #[error("drum key {0} has no single-hex-digit spelling")]
    NoDrumKey(u8),
    #[error("layout is not one the generator can produce: {0}")]
    InvalidLayout(#[from] LayoutError),
    #[error("{0}")]
    InvalidParams(#[from] crate::model::validation::ValidationError),
}
