//! Song-snapshot undo: one stack for tracker, pattern, library and transport edits.
//!
//! The snapshot is the whole song, embedded library included. The stack stops at
//! [`UNDO_CAP`] snapshots; pushing clears redo. Restoring clamps the tracker cursor and
//! refreshes its derived lanes, closes its sub-editors, and closes the tracker itself
//! when the restored pool is empty. It does not restore a range selection.

use super::app::App;

/// Maximum number of undo snapshots.
pub const UNDO_CAP: usize = 100;

impl App {
    /// Snapshot the song before a mutation. Copy, transpose and selection changes do not.
    pub(crate) fn push_undo(&mut self) {
        let Some(song) = self.song.as_ref() else {
            return;
        };
        self.undo.push_back(song.clone());
        if self.undo.len() > UNDO_CAP {
            self.undo.pop_front();
        }
        self.redo.clear();
    }

    /// Restore the previous song snapshot.
    pub(crate) fn undo(&mut self) {
        if let Some(tracker) = self.tracker.as_mut() {
            tracker.spans = None;
        }
        if self.is_playing() {
            return;
        }
        let Some(previous) = self.undo.pop_back() else {
            self.set_status("Cannot undo");
            return;
        };
        let Some(current) = self.song.replace(previous) else {
            self.set_status("Cannot undo");
            return;
        };
        self.redo.push(current);
        self.after_restore();
        self.set_status("Undone");
    }

    /// Reapply the last undone snapshot.
    pub(crate) fn redo(&mut self) {
        if let Some(tracker) = self.tracker.as_mut() {
            tracker.spans = None;
        }
        if self.is_playing() {
            return;
        }
        let Some(next) = self.redo.pop() else {
            self.set_status("Cannot redo");
            return;
        };
        let Some(current) = self.song.replace(next) else {
            self.set_status("Cannot redo");
            return;
        };
        self.undo.push_back(current);
        self.after_restore();
        self.set_status("Redone");
    }

    fn after_restore(&mut self) {
        self.dirty = true;
        self.export_summary = None;
        self.bump_document_revision();
        // The restored snapshot predates the generation that produced the
        // retained warnings; both are invalidated here, the one path undo
        // and redo share.
        self.clear_for_restore();
        self.step_view = None;
        if let Some(song) = self.song.as_ref() {
            self.audio.set_library(&song.libraries);
        }
        let tracker_open = match self.tracker.as_mut() {
            Some(tracker) => {
                let valid = tracker.clamp_to_song(self.song.as_ref());
                if valid {
                    tracker.tone.editing = false;
                    tracker.params = None;
                    tracker.spans = None;
                }
                valid
            }
            None => false,
        };
        if self.tracker.is_some() && !tracker_open {
            super::tracker::close(self);
        } else if tracker_open {
            self.tracker_lane_tone = super::tracker::current_lane_tone(self);
        }
        // The restored song may have clamped the Tracker onto another
        // pattern; retained regeneration settings must never follow it.
        let retained_stale = self.tracker_regeneration.as_ref().is_some_and(|retained| {
            !self
                .tracker
                .as_ref()
                .is_some_and(|tracker| tracker.pattern_id == retained.pattern_id)
        });
        if retained_stale {
            self.tracker_regeneration = None;
        }
    }
}
