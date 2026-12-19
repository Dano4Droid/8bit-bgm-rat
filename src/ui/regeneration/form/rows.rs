//! The regeneration overlay's target and row catalog: every row, its label
//! and its classification, in display order.

use crate::model::ids::PatternId;
use crate::model::song::{Pattern, Song};

/// Which regeneration target the overlay was opened for. Captured at open and
/// fixed while the overlay is open. A slot target also captures the source
/// pattern id occupying that slot so stale targets can be refused inline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RegenerationTarget {
    Pattern {
        pattern_id: PatternId,
        name: String,
    },
    ArrangementSlot {
        slot: usize,
        pattern_id: PatternId,
        name: String,
    },
}

impl RegenerationTarget {
    /// The current pattern this target regenerates, or `None` when the song or
    /// pattern is missing or an arrangement slot no longer references the
    /// captured source pattern.
    pub fn pattern<'a>(&self, song: &'a Song) -> Option<&'a Pattern> {
        match self {
            Self::Pattern { pattern_id, .. } => song.pattern(*pattern_id),
            Self::ArrangementSlot {
                slot, pattern_id, ..
            } => song
                .arrangement
                .get(*slot)
                .filter(|current| *current == pattern_id)
                .and_then(|_| song.pattern(*pattern_id)),
        }
    }

    /// The fixed overlay title for this target.
    pub fn title(&self) -> String {
        match self {
            Self::Pattern { pattern_id, name } => {
                format!("Regeneration — pattern {pattern_id} ({name})")
            }
            Self::ArrangementSlot { slot, name, .. } => {
                format!("Regeneration — slot {slot} ({name})")
            }
        }
    }
}

/// Every row of the overlay, in display order: field rows first, then the
/// three action rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Row {
    Seed,
    KeepSeed,
    Bass,
    Drums,
    BassQuantize,
    MeloTone,
    SubTone,
    LowestNote,
    Density,
    Use16,
    Transpose,
    Layout,
    BassRow,
    DrumsRow,
    FreezeMelody,
    FreezeBass,
    FreezeSub,
    FreezeDrums,
    FreezeReverb,
    FreezeTiming,
    FreezeChannel1,
    FreezeChannel2,
    FreezeChannel3,
    FreezeChannel4,
    PreviewCandidate,
    CommitRegeneration,
    Close,
}

/// Every row in display order.
const ALL_ROWS: [Row; 27] = [
    Row::Seed,
    Row::KeepSeed,
    Row::Bass,
    Row::Drums,
    Row::BassQuantize,
    Row::MeloTone,
    Row::SubTone,
    Row::LowestNote,
    Row::Density,
    Row::Use16,
    Row::Transpose,
    Row::Layout,
    Row::BassRow,
    Row::DrumsRow,
    Row::FreezeMelody,
    Row::FreezeBass,
    Row::FreezeSub,
    Row::FreezeDrums,
    Row::FreezeReverb,
    Row::FreezeTiming,
    Row::FreezeChannel1,
    Row::FreezeChannel2,
    Row::FreezeChannel3,
    Row::FreezeChannel4,
    Row::PreviewCandidate,
    Row::CommitRegeneration,
    Row::Close,
];

impl Row {
    /// Every row the overlay shows, in order.
    pub fn all() -> &'static [Row] {
        &ALL_ROWS
    }

    /// Whether activating the row runs an action instead of editing a value.
    pub fn is_action(self) -> bool {
        matches!(
            self,
            Self::PreviewCandidate | Self::CommitRegeneration | Self::Close
        )
    }

    /// The freeze table index for a freeze row, in display order.
    pub fn freeze_index(self) -> Option<usize> {
        match self {
            Self::FreezeMelody => Some(0),
            Self::FreezeBass => Some(1),
            Self::FreezeSub => Some(2),
            Self::FreezeDrums => Some(3),
            Self::FreezeReverb => Some(4),
            Self::FreezeTiming => Some(5),
            Self::FreezeChannel1 => Some(6),
            Self::FreezeChannel2 => Some(7),
            Self::FreezeChannel3 => Some(8),
            Self::FreezeChannel4 => Some(9),
            _ => None,
        }
    }

    /// Whether the row is one of the freeze toggle rows.
    pub fn is_freeze(self) -> bool {
        self.freeze_index().is_some()
    }

    /// Whether Backspace/Delete resets this override row to `unchanged`.
    pub fn is_override(self) -> bool {
        matches!(
            self,
            Self::Bass
                | Self::Drums
                | Self::BassQuantize
                | Self::MeloTone
                | Self::SubTone
                | Self::LowestNote
                | Self::Density
                | Self::Use16
                | Self::Transpose
                | Self::Layout
                | Self::BassRow
                | Self::DrumsRow
        )
    }

    /// The row's label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Seed => "seed",
            Self::KeepSeed => "keep seed",
            Self::Bass => "bass",
            Self::Drums => "drums",
            Self::BassQuantize => "bass quantize",
            Self::MeloTone => "melody tone",
            Self::SubTone => "sub tone",
            Self::LowestNote => "lowest note",
            Self::Density => "density",
            Self::Use16 => "use 16ths",
            Self::Transpose => "transpose",
            Self::Layout => "default layout",
            Self::BassRow => "bass row",
            Self::DrumsRow => "drums row",
            Self::FreezeMelody => "freeze melody",
            Self::FreezeBass => "freeze bass",
            Self::FreezeSub => "freeze sub",
            Self::FreezeDrums => "freeze drums",
            Self::FreezeReverb => "freeze reverb",
            Self::FreezeTiming => "freeze timing",
            Self::FreezeChannel1 => "freeze channel 1",
            Self::FreezeChannel2 => "freeze channel 2",
            Self::FreezeChannel3 => "freeze channel 3",
            Self::FreezeChannel4 => "freeze channel 4",
            Self::PreviewCandidate => "Preview candidate",
            Self::CommitRegeneration => "Commit regeneration",
            Self::Close => "Close",
        }
    }
}
