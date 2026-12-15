//! Arrangement-slot mutations: insert, replace, duplicate and remove slots in
//! the open song's arrangement, each under one undo snapshot.

use super::super::app::App;

impl App {
    /// Insert the selected pool pattern into the arrangement at the cursor slot.
    pub(crate) fn insert_arrangement_reference(&mut self) {
        let Some(id) = self.selected_pool() else {
            return;
        };
        if self.song.is_none() {
            return;
        }
        let old_len = self.song.as_ref().map_or(0, |song| song.arrangement.len());
        let index = self.arrangement_selection.min(old_len);
        self.extend_play_range_for_insert(index, old_len);
        self.push_undo();
        let Some(song) = self.song.as_mut() else {
            return;
        };
        song.arrangement.insert(index, id);
        if song.arrangement.len() == 1 {
            song.playback.play_start = 0;
            song.playback.play_end = 0;
        }
        self.clamp_play_range();
        self.mark_edited();
    }

    /// Replace the reference in the slot at the arrangement cursor with the
    /// selected pool pattern.
    ///
    /// Only that one entry changes: no slot is added, so the play range, the
    /// cursor and every pattern definition stay as they are. A slot that
    /// already holds the selected pattern is a true no-op — no snapshot, no
    /// dirty flag. An empty arrangement falls back to the insert path.
    pub(crate) fn replace_arrangement_reference(&mut self) {
        let Some(id) = self.selected_pool() else {
            return;
        };
        let Some(song) = self.song.as_ref() else {
            return;
        };
        if song.arrangement.is_empty() {
            self.insert_arrangement_reference();
            return;
        }
        let index = self.arrangement_selection.min(song.arrangement.len() - 1);
        if song.arrangement[index] == id {
            return;
        }
        self.push_undo();
        let Some(song) = self.song.as_mut() else {
            return;
        };
        song.arrangement[index] = id;
        self.mark_edited();
    }

    /// Duplicate the focused arrangement slot as a new pool pattern (cloned and
    /// named like [`Self::copy_pattern`]), under one undo snapshot. No focused
    /// slot or missing pool pattern: no-op.
    pub(crate) fn duplicate_arrangement_slot_as_pattern(&mut self) {
        let selection = self.arrangement_selection;
        let Some(song) = self.song.as_ref() else {
            return;
        };
        let Some(source_id) = song.arrangement.get(selection).copied() else {
            return;
        };
        let Some(source) = song.pattern(source_id).cloned() else {
            return;
        };
        let old_len = song.arrangement.len();
        let new_id = song
            .patterns
            .iter()
            .map(|pattern| pattern.id)
            .max()
            .unwrap_or(0)
            + 1;
        self.push_undo();
        self.extend_play_range_for_insert(selection + 1, old_len);
        let Some(song) = self.song.as_mut() else {
            return;
        };
        let mut copy = source;
        copy.id = new_id;
        copy.name = format!("{}*", copy.name);
        song.patterns.push(copy);
        song.arrangement.insert(selection + 1, new_id);
        self.arrangement_selection = selection + 1;
        self.pool_selection = Some(new_id);
        self.clamp_play_range();
        self.mark_edited();
    }

    /// Duplicate the focused arrangement slot as another reference.
    pub(crate) fn duplicate_arrangement_slot(&mut self) {
        let Some(id) = self
            .song
            .as_ref()
            .and_then(|song| song.arrangement.get(self.arrangement_selection))
            .copied()
        else {
            return;
        };
        let old_len = self.song.as_ref().map_or(0, |song| song.arrangement.len());
        self.extend_play_range_for_insert(self.arrangement_selection + 1, old_len);
        self.push_undo();
        let Some(song) = self.song.as_mut() else {
            return;
        };
        song.arrangement.insert(self.arrangement_selection + 1, id);
        self.arrangement_selection += 1;
        self.clamp_play_range();
        self.mark_edited();
    }

    /// Remove the focused arrangement slot.
    pub(crate) fn remove_arrangement_slot(&mut self) {
        let within = self
            .song
            .as_ref()
            .is_some_and(|song| self.arrangement_selection < song.arrangement.len());
        if !within {
            return;
        }
        self.push_undo();
        let Some(song) = self.song.as_mut() else {
            return;
        };
        song.arrangement.remove(self.arrangement_selection);
        let len = song.arrangement.len();
        self.clamp_play_range();
        if self.arrangement_selection >= len {
            self.arrangement_selection = len.saturating_sub(1);
        }
        self.mark_edited();
    }

    /// Move the focused arrangement slot by `delta`, clamped.
    pub(crate) fn move_arrangement_slot(&mut self, delta: i32) {
        let Some(len) = self.song.as_ref().map(|song| song.arrangement.len()) else {
            return;
        };
        if len < 2 {
            return;
        }
        let from = self.arrangement_selection.min(len - 1);
        let to = (from as i32 + delta).clamp(0, len as i32 - 1) as usize;
        if from == to {
            return;
        }
        self.push_undo();
        let Some(song) = self.song.as_mut() else {
            return;
        };
        song.arrangement.swap(from, to);
        self.arrangement_selection = to;
        self.clamp_play_range();
        self.mark_edited();
    }
}
