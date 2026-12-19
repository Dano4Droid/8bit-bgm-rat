//! UI-independent SFX domain and storage service.
//!
//! Owns SFX documents and their workspace storage without importing the
//! music model, tracker, generator, or music UI operation layer.

mod document;
mod error;
mod grid;
mod history;
mod mml;
mod service;
pub mod storage;
mod timing;

pub use document::{MAX_VOICES, MIN_VOICES, SfxDocument, validate_voice};
pub use error::{ConversionReason, SfxError};
pub use grid::{GridCell, GridVoice, SfxGrid, display_pitch};
pub use mml::SharedTempo;
pub use service::{RawPlayback, SfxExport, SfxService, SyncedPlayback};
pub use timing::SfxTimingPlan;

/// Pyxel MML octave bounds for SFX note entry.
pub const MIN_OCTAVE: i8 = -1;
/// Highest Pyxel MML octave for SFX note entry.
pub const MAX_OCTAVE: i8 = 9;

/// Pyxel MML audition note for one written pitch and tone, on the reserved channel
/// contract. Uses the pinned defaults `V100` and `Q80`; `None` outside 0..=132.
pub(crate) fn note_audition_mml(pitch: u8, tone: u32) -> Option<String> {
    let (octave, letter, accidental) = mml::serialize::pitch_parts(u32::from(pitch))?;
    let accidental = accidental.map_or_else(String::new, String::from);
    Some(format!("@{tone} V100 Q80 O{octave} {letter}{accidental}16"))
}

#[cfg(test)]
mod command_tests;

#[cfg(test)]
mod export_tests;
#[cfg(test)]
mod grid_edit_tests;
#[cfg(test)]
mod grid_tests;
#[cfg(test)]
mod lifecycle_tests;
#[cfg(test)]
mod playback_tests;
#[cfg(test)]
mod tempo_timing_tests;
#[cfg(test)]
mod tests;
