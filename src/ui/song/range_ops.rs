//! Song play-range operations shared by the keyboard, the drag handles and generation.
//!
//! The set/reset mutations live in the shared operation layer (keeping the
//! no-undo-snapshot carve-out and the stop-on-change rule); this module
//! keeps the range geometry helpers the operations and generation compose
//! with.

use super::super::app::App;
use super::super::operations::{OperationOutput, OperationRequest, execute};

impl App {
    /// Reset the play range to the whole arrangement (`0/0` when it is empty),
    /// through the operation layer.
    ///
    /// The manual reset keeps its historical dirty-on-write behavior even
    /// when the range already covers everything; only the operation API's
    /// `reset_play_range` aligns no-ops with the other document mutations.
    pub(crate) fn reset_play_range(&mut self) {
        self.execute_manual_play_range(OperationRequest::ResetPlayRange);
    }

    /// Set the start handle, clamped against the end handle, through the
    /// operation layer.
    ///
    /// Like the manual reset, the GUI handle setters keep their historical
    /// dirty-on-write behavior on a no-op; only the operation API's
    /// `set_play_range` aligns no-ops with the other document mutations. An
    /// empty arrangement was and remains a silent early return.
    pub(crate) fn set_play_start(&mut self, slot: usize) {
        self.execute_manual_play_range(OperationRequest::SetPlayRange {
            play_start: Some(slot),
            play_end: None,
        });
    }

    /// Set the end handle, clamped against the start handle, through the
    /// operation layer.
    pub(crate) fn set_play_end(&mut self, slot: usize) {
        self.execute_manual_play_range(OperationRequest::SetPlayRange {
            play_start: None,
            play_end: Some(slot),
        });
    }

    /// Run a manually issued range operation, marking the song dirty even on
    /// an unchanged answer; the operation API keeps the changed-only rule.
    /// Setting either handle on an empty arrangement stays a silent early
    /// return, while reset still marks its historical dirty-on-write no-op.
    fn execute_manual_play_range(&mut self, request: OperationRequest) {
        if self.song.is_none() {
            return;
        }
        if matches!(&request, OperationRequest::SetPlayRange { .. })
            && self
                .song
                .as_ref()
                .is_some_and(|song| song.arrangement.is_empty())
        {
            return;
        }
        match execute(self, request) {
            Ok(OperationOutput::PlayRangeUpdated { changed: false, .. }) => self.mark_edited(),
            Ok(_) => {}
            Err(error) => self.set_status(error.message()),
        }
    }

    /// Stop a running song transport; a changed range is never restarted
    /// automatically — the user resumes with the transport key.
    pub(crate) fn stop_playback_if_song(&mut self) {
        if self.playing == super::super::playback::PlaybackKind::Song {
            self.stop_transport();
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

/// Resolve one play-range drag column to a clamped slot and move its handle.
pub(crate) fn drag_range_handle(app: &mut App, drag: super::PlayDrag, column: u16) {
    let Some((rect, len)) = app.range_strip else {
        return;
    };
    if rect.width == 0 || len == 0 {
        return;
    }
    let handle = match drag {
        super::PlayDrag::Handle(handle) => handle,
        super::PlayDrag::Tie { column: from } if column > from => super::RangeHandle::End,
        super::PlayDrag::Tie { column: from } if column < from => super::RangeHandle::Start,
        super::PlayDrag::Tie { .. } => return,
    };
    let offset = column.saturating_sub(rect.x) as usize;
    let slot = (offset * len / usize::from(rect.width)).min(len - 1);
    match handle {
        super::RangeHandle::Start => app.set_play_start(slot),
        super::RangeHandle::End => app.set_play_end(slot),
    }
}
