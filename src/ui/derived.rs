//! App-owned, revision-keyed derived song cache.
//!
//! Pure calculations remain the source of truth; this module only remembers
//! their outcome for one document revision. Interior mutability keeps the
//! shared-reference read and status boundaries unchanged. Entries are never
//! persisted or included in the stored song.

use std::cell::RefCell;

use crate::model::song::Song;

use super::operations::song_duration::{self, SongDurationFacts};

/// Lazily populated derived facts for the open document.
#[derive(Default)]
pub(crate) struct DerivedCache {
    duration: RefCell<Option<DurationEntry>>,
}

struct DurationEntry {
    revision: u64,
    outcome: Result<SongDurationFacts, String>,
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
}
