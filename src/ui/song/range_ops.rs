//! Song play-range operations shared by the keyboard, the drag handles and generation.

use super::super::app::App;

impl App {
    /// Reset the play range to the whole arrangement (`0/0` when it is empty).
    pub(crate) fn reset_play_range(&mut self) {
        let Some(song) = self.song.as_mut() else {
            return;
        };
        song.playback.play_start = 0;
        song.playback.play_end = song.arrangement.len().saturating_sub(1);
        self.mark_edited();
        self.restart_playback_if_song();
    }

    /// Set the start handle, clamped against the end handle.
    pub(crate) fn set_play_start(&mut self, slot: usize) {
        let Some(song) = self.song.as_mut() else {
            return;
        };
        let Some(last) = song.arrangement.len().checked_sub(1) else {
            return;
        };
        song.playback.play_start = slot.min(last).min(song.playback.play_end);
        self.mark_edited();
        self.restart_playback_if_song();
    }

    /// Set the end handle, clamped against the start handle.
    pub(crate) fn set_play_end(&mut self, slot: usize) {
        let Some(song) = self.song.as_mut() else {
            return;
        };
        let Some(last) = song.arrangement.len().checked_sub(1) else {
            return;
        };
        song.playback.play_end = slot.min(last).max(song.playback.play_start);
        self.mark_edited();
        self.restart_playback_if_song();
    }

    /// Restart a running song transport so a changed range is heard immediately.
    pub(crate) fn restart_playback_if_song(&mut self) {
        if self.playing == super::super::playback::PlaybackKind::Song {
            self.stop_transport();
            self.toggle_song_transport();
        }
    }

    /// Keep the handled range over the same slots after a slot is inserted at
    /// `index` into an arrangement that had `old_len` slots.
    ///
    /// Inserting at or before the end handle shifts the tail one slot right, so
    /// the end grows with it; appending to a range that already covered the whole
    /// arrangement keeps it whole instead of dropping the new slot.
    pub(crate) fn extend_play_range_for_insert(&mut self, index: usize, old_len: usize) {
        let Some(song) = self.song.as_mut() else {
            return;
        };
        let playback = &mut song.playback;
        if index <= playback.play_end || playback.play_end + 1 == old_len {
            playback.play_end = playback.play_end.saturating_add(1);
        }
    }

    /// Clamp both handles into the arrangement, keeping `start <= end`.
    pub(crate) fn clamp_play_range(&mut self) {
        let Some(song) = self.song.as_mut() else {
            return;
        };
        let len = song.arrangement.len();
        if len == 0 {
            song.playback.play_start = 0;
            song.playback.play_end = 0;
            return;
        }
        let last = len - 1;
        song.playback.play_start = song.playback.play_start.min(last);
        song.playback.play_end = song.playback.play_end.min(last);
        if song.playback.play_start > song.playback.play_end {
            song.playback.play_start = song.playback.play_end;
        }
    }
}
