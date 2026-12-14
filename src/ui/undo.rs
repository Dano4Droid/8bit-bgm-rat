//! Song-snapshot undo: one stack for tracker, pattern, library and transport edits.
//!
//! The snapshot is the whole song, embedded library included. The stack stops at
//! [`UNDO_CAP`] snapshots; pushing clears redo. Restoring clamps the tracker cursor but
//! does not restore the lane or a range selection.

use super::app::App;

/// Maximum number of undo snapshots.
pub const UNDO_CAP: usize = 100;

impl App {
    /// Snapshot the song before a mutation. Copy, transpose and selection changes do not.
    pub(crate) fn push_undo(&mut self) {
        let Some(song) = self.song.as_ref() else {
            return;
        };
        self.undo.push(song.clone());
        if self.undo.len() > UNDO_CAP {
            self.undo.remove(0);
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
        let Some(previous) = self.undo.pop() else {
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
        self.undo.push(current);
        self.after_restore();
        self.set_status("Redone");
    }

    fn after_restore(&mut self) {
        self.dirty = true;
        self.export_summary = None;
        self.step_view = None;
        if let Some(song) = self.song.as_ref() {
            self.audio.set_library(&song.libraries);
        }
        if let Some(tracker) = self.tracker.as_mut() {
            tracker.clamp_to_song(self.song.as_ref());
        }
    }
}
