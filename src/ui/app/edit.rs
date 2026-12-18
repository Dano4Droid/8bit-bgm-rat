//! Status line, edit marking and document revision bookkeeping for [`super::App`].

use std::rc::Rc;
use std::time::Instant;

use crate::model::song::Song;

use super::super::operations::song_analysis::{LoopSeam, SongAnalysis};
use super::super::operations::song_duration::SongDurationFacts;
use super::super::song::SongRows;
use super::super::status;
use super::App;

impl App {
    /// The visible transient message.
    pub fn status_message(&self) -> Option<&str> {
        self.status.visible(Instant::now())
    }

    /// The full status line text.
    pub fn status_text(&self) -> String {
        status::line(self)
    }

    /// Show a transient status message.
    pub fn set_status(&mut self, message: impl Into<String>) {
        self.status.set_at(message, Instant::now());
    }

    /// Clear the transient message; every mutating edit calls this.
    pub fn mark_edited(&mut self) {
        self.status.clear();
        self.dirty = true;
        self.export_summary = None;
        self.bump_document_revision();
    }

    /// The open document's monotonic revision; runtime process state only.
    pub(crate) fn document_revision(&self) -> u64 {
        self.document_revision
    }

    /// Advance the document revision after a committed song change.
    /// Over-bumping a harmless non-change is acceptable; missing a bump is a
    /// defect.
    pub(crate) fn bump_document_revision(&mut self) {
        self.document_revision = self.document_revision.saturating_add(1);
    }

    /// The cached play-range duration outcome for `song` at the current
    /// document revision.
    pub(crate) fn cached_duration(&self, song: &Song) -> Result<SongDurationFacts, String> {
        self.derived.duration(song, self.document_revision())
    }

    /// The cached compile-free loop seam for `song` at the current revision.
    pub(crate) fn cached_seam(&self, song: &Song) -> Option<LoopSeam> {
        self.derived.seam(song, self.document_revision())
    }

    /// The cached full song analysis for `song` at the current revision.
    pub(crate) fn cached_analysis(&self, song: &Song) -> SongAnalysis {
        self.derived.analysis(song, self.document_revision())
    }

    /// The cached Song page rows and lookup/count maps for `song` at the
    /// current revision.
    pub(crate) fn cached_song_rows(&self, song: &Song) -> Rc<SongRows> {
        self.derived.song_rows(song, self.document_revision())
    }
}
