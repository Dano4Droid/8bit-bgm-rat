//! App-owned, revision-keyed derived song cache.
//!
//! Pure calculations remain the source of truth; this module only remembers
//! their outcome for one document revision. Interior mutability keeps the
//! shared-reference read and status boundaries unchanged. Entries are never
//! persisted or included in the stored song.

use std::cell::RefCell;
use std::rc::Rc;

use crate::model::song::Song;

use super::operations::song_analysis::{self, AnalyzedPattern, LoopSeam, SongAnalysis};
use super::operations::song_duration::{self, SongDurationFacts};
use super::song::{SongRows, derive_rows};

/// Lazily populated derived facts for the open document.
#[derive(Default)]
pub(crate) struct DerivedCache {
    duration: RefCell<Option<DurationEntry>>,
    seam: RefCell<Option<SeamEntry>>,
    patterns: RefCell<Option<PatternsEntry>>,
    analysis: RefCell<Option<AnalysisEntry>>,
    rows: RefCell<Option<RowsEntry>>,
}

struct DurationEntry {
    revision: u64,
    outcome: Result<SongDurationFacts, String>,
}

struct SeamEntry {
    revision: u64,
    seam: Option<LoopSeam>,
}

struct PatternsEntry {
    revision: u64,
    patterns: Rc<Vec<AnalyzedPattern>>,
}

struct AnalysisEntry {
    revision: u64,
    analysis: SongAnalysis,
}

struct RowsEntry {
    revision: u64,
    rows: Rc<SongRows>,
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

    /// The compile-free per-pattern diagnostics for `song` at `revision`.
    pub(crate) fn pattern_analysis(&self, song: &Song, revision: u64) -> Rc<Vec<AnalyzedPattern>> {
        if let Some(entry) = self.patterns.borrow().as_ref()
            && entry.revision == revision
        {
            return Rc::clone(&entry.patterns);
        }
        let patterns = Rc::new(song_analysis::analyze_patterns(song));
        *self.patterns.borrow_mut() = Some(PatternsEntry {
            revision,
            patterns: Rc::clone(&patterns),
        });
        patterns
    }

    /// The full song analysis for `song` at `revision`, consuming the shared
    /// duration outcome and cached per-pattern diagnostics so analysis and
    /// duration reads compile at most once.
    pub(crate) fn analysis(&self, song: &Song, revision: u64) -> SongAnalysis {
        if let Some(entry) = self.analysis.borrow().as_ref()
            && entry.revision == revision
        {
            return entry.analysis.clone();
        }
        let patterns = self.pattern_analysis(song, revision);
        let duration = self.duration(song, revision).ok();
        let analysis =
            song_analysis::analyze_with_patterns(song, duration, patterns.as_ref().clone());
        *self.analysis.borrow_mut() = Some(AnalysisEntry {
            revision,
            analysis: analysis.clone(),
        });
        analysis
    }

    /// The Song page's pool and arrangement rows with lookup/count maps for
    /// `song` at `revision`, reusing the cached per-pattern diagnostics for
    /// warning markers without compiling.
    pub(crate) fn song_rows(&self, song: &Song, revision: u64) -> Rc<SongRows> {
        if let Some(entry) = self.rows.borrow().as_ref()
            && entry.revision == revision
        {
            return Rc::clone(&entry.rows);
        }
        let diagnostics = self.pattern_analysis(song, revision);
        let rows = Rc::new(derive_rows(song, &diagnostics));
        *self.rows.borrow_mut() = Some(RowsEntry {
            revision,
            rows: Rc::clone(&rows),
        });
        rows
    }
}
