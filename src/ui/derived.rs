//! App-owned, revision-keyed derived song cache.
//!
//! Pure calculations remain the source of truth; this module only remembers
//! their outcome for one document revision. Interior mutability keeps the
//! shared-reference read and status boundaries unchanged. Entries are never
//! persisted or included in the stored song.

use std::cell::RefCell;

use crate::model::song::Song;

use super::operations::song_analysis::{self, LoopSeam, SongAnalysis};
use super::operations::song_duration::{self, SongDurationFacts};

/// Lazily populated derived facts for the open document.
#[derive(Default)]
pub(crate) struct DerivedCache {
    duration: RefCell<Option<DurationEntry>>,
    seam: RefCell<Option<SeamEntry>>,
    analysis: RefCell<Option<AnalysisEntry>>,
}

struct DurationEntry {
    revision: u64,
    outcome: Result<SongDurationFacts, String>,
}

struct SeamEntry {
    revision: u64,
    seam: Option<LoopSeam>,
}

struct AnalysisEntry {
    revision: u64,
    analysis: SongAnalysis,
}

impl DerivedCache {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The duration outcome for `song` at `revision`, computed once per
    /// revision. Failures are cached too, so an unmeasurable or uncompilable
    /// song is not recompiled on every frame or read.
    pub(crate) fn duration(&self, song: &Song, revision: u64) -> Result<SongDurationFacts, String> {
        if let Some(entry) = self.duration.borrow().as_ref()
            && entry.revision == revision
        {
            return entry.outcome.clone();
        }
        let outcome = song_duration::measure(song);
        *self.duration.borrow_mut() = Some(DurationEntry {
            revision,
            outcome: outcome.clone(),
        });
        outcome
    }

    /// The compile-free loop seam for `song` at `revision`. Never measures
    /// duration or compiles the song; cached including the no-seam outcome.
    pub(crate) fn seam(&self, song: &Song, revision: u64) -> Option<LoopSeam> {
        if let Some(entry) = self.seam.borrow().as_ref()
            && entry.revision == revision
        {
            return entry.seam.clone();
        }
        let seam = song_analysis::loop_seam(song);
        *self.seam.borrow_mut() = Some(SeamEntry {
            revision,
            seam: seam.clone(),
        });
        seam
    }

    /// The full song analysis for `song` at `revision`, consuming the shared
    /// duration outcome so analysis and duration reads compile at most once.
    pub(crate) fn analysis(&self, song: &Song, revision: u64) -> SongAnalysis {
        if let Some(entry) = self.analysis.borrow().as_ref()
            && entry.revision == revision
        {
            return entry.analysis.clone();
        }
        let duration = self.duration(song, revision).ok();
        let analysis = song_analysis::analyze(song, duration);
        *self.analysis.borrow_mut() = Some(AnalysisEntry {
            revision,
            analysis: analysis.clone(),
        });
        analysis
    }
}
