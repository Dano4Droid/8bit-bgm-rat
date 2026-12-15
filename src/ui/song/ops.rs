//! Song-page operations: pool/arrangement editing, the play range and Generate hand-off.

use crate::model::ids::PatternId;
use crate::model::song::{PATTERN_STEPS, Pattern};
use crate::model::step::Step;

use super::super::app::App;
use super::super::dialog::{Dialog, TextAction};
use super::super::format::move_selection;
use super::SongPane;

impl App {
    /// The pattern id selected in the pool.
    pub(crate) fn selected_pool(&self) -> Option<PatternId> {
        let song = self.song.as_ref()?;
        if let Some(id) = self.pool_selection
            && song.pattern(id).is_some()
        {
            return Some(id);
        }
        song.patterns.first().map(|pattern| pattern.id)
    }

    /// Apply a Generate song result: pool, arrangement, whole-range handles and tempo.
    pub(crate) fn apply_generated_song(
        &mut self,
        patterns: Vec<Pattern>,
        arrangement: Vec<PatternId>,
        speed: u16,
    ) {
        if self.song.is_none() {
            return;
        }
        // The new pool and arrangement replace everything the song or
        // tracker transport compiled, so the old audio must not keep playing.
        self.stop_playback_if_song_replaced();
        let Some(song) = self.song.as_mut() else {
            return;
        };
        self.pool_selection = patterns.first().map(|pattern| pattern.id);
        song.generator.speed = speed;
        song.patterns = patterns;
        song.arrangement = arrangement;
        song.playback.play_start = 0;
        song.playback.play_end = song.arrangement.len().saturating_sub(1);
        self.arrangement_selection = 0;
        self.song_pool_scroll = 0;
        self.song_arrangement_scroll = 0;
        self.markers.clear();
        self.mark_edited();
    }

    fn remove_pattern_slots(&mut self, id: PatternId) {
        let Some(song) = self.song.as_mut() else {
            return;
        };
        song.arrangement.retain(|slot| *slot != id);
        let len = song.arrangement.len();
        self.clamp_play_range();
        self.arrangement_selection = self.arrangement_selection.min(len.saturating_sub(1));
    }

    /// Delete a pool pattern and its slots; the caller confirms when it is referenced.
    pub(crate) fn delete_pattern(&mut self, id: PatternId) {
        if self
            .song
            .as_ref()
            .is_some_and(|song| song.pattern(id).is_some())
        {
            self.push_undo();
        }
        let Some(song) = self.song.as_mut() else {
            return;
        };
        song.patterns.retain(|pattern| pattern.id != id);
        let next_selection = song.patterns.first().map(|pattern| pattern.id);
        if self.pool_selection == Some(id) {
            self.pool_selection = next_selection;
        }
        self.remove_pattern_slots(id);
        self.mark_edited();
    }

    /// Duplicate a pool pattern under a new id with `"*"` appended to its name.
    pub(crate) fn copy_pattern(&mut self, id: PatternId) {
        let Some(source) = self
            .song
            .as_ref()
            .and_then(|song| song.pattern(id))
            .cloned()
        else {
            return;
        };
        self.push_undo();
        let Some(song) = self.song.as_mut() else {
            return;
        };
        let new_id = song
            .patterns
            .iter()
            .map(|pattern| pattern.id)
            .max()
            .unwrap_or(0)
            + 1;
        let mut copy = source;
        copy.id = new_id;
        copy.name = format!("{}*", copy.name);
        song.patterns.push(copy);
        self.pool_selection = Some(new_id);
        self.mark_edited();
    }

    /// Open the rename prompt for the selected pool pattern, whichever pane is focused.
    pub(crate) fn prompt_rename_pattern(&mut self) {
        let Some(id) = self.selected_pool() else {
            return;
        };
        let Some(pattern) = self.song.as_ref().and_then(|song| song.pattern(id)) else {
            return;
        };
        let name = pattern.name.clone();
        self.dialog = Some(Dialog::text_pattern_name(
            "Rename pattern",
            &name,
            TextAction::RenamePattern(id),
        ));
    }

    /// Rename a pool pattern: one undo snapshot, then the name write and dirty mark.
    ///
    /// An unchanged name, or a pattern that is already gone, closes the prompt with no
    /// snapshot and no dirty flag.
    pub(crate) fn rename_pattern(&mut self, id: PatternId, value: &str) -> bool {
        let Some(current) = self
            .song
            .as_ref()
            .and_then(|song| song.pattern(id))
            .map(|pattern| pattern.name.clone())
        else {
            return true;
        };
        if current == value {
            return true;
        }
        self.push_undo();
        if let Some(pattern) = self
            .song
            .as_mut()
            .and_then(|song| song.patterns.iter_mut().find(|pattern| pattern.id == id))
        {
            pattern.name = value.to_owned();
        }
        self.mark_edited();
        self.set_status("Renamed");
        true
    }

    /// Append a new empty pattern to the pool.
    pub(crate) fn new_empty_pattern(&mut self) {
        if self.song.is_none() {
            return;
        }
        self.push_undo();
        let Some(song) = self.song.as_mut() else {
            return;
        };
        let id = song
            .patterns
            .iter()
            .map(|pattern| pattern.id)
            .max()
            .unwrap_or(0)
            + 1;
        let name = format!("Pattern {}", song.patterns.len() + 1);
        song.patterns.push(Pattern {
            id,
            name,
            chord_spans: Vec::new(),
            layout: None,
            origin: None,
            steps: vec![Step::empty(); PATTERN_STEPS],
        });
        self.pool_selection = Some(id);
        self.mark_edited();
    }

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

    /// Move the focused pane's selection by `delta`, clamped.
    pub(crate) fn move_song_selection(&mut self, delta: i32) {
        match self.song_focus {
            SongPane::Pool => {
                let len = self.song.as_ref().map_or(0, |song| song.patterns.len());
                if len == 0 {
                    return;
                }
                let mut index = self
                    .selected_pool()
                    .and_then(|id| {
                        self.song
                            .as_ref()?
                            .patterns
                            .iter()
                            .position(|pattern| pattern.id == id)
                    })
                    .unwrap_or(0);
                move_selection(&mut index, len, delta);
                self.pool_selection = self
                    .song
                    .as_ref()
                    .and_then(|song| song.patterns.get(index))
                    .map(|pattern| pattern.id);
            }
            SongPane::Arrangement => {
                let len = self.song.as_ref().map_or(0, |song| song.arrangement.len());
                if len == 0 {
                    return;
                }
                move_selection(&mut self.arrangement_selection, len, delta);
            }
        }
    }

    /// Move the focused pool pattern or arrangement slot by `delta`.
    pub(crate) fn move_song_item(&mut self, delta: i32) {
        match self.song_focus {
            SongPane::Pool => {
                let Some(id) = self.selected_pool() else {
                    return;
                };
                let Some(from) = self
                    .song
                    .as_ref()
                    .and_then(|song| song.patterns.iter().position(|pattern| pattern.id == id))
                else {
                    return;
                };
                let len = self.song.as_ref().map_or(0, |song| song.patterns.len());
                let to = (from as i32 + delta).clamp(0, len as i32 - 1) as usize;
                if from == to {
                    return;
                }
                self.push_undo();
                if let Some(song) = self.song.as_mut() {
                    let pattern = song.patterns.remove(from);
                    song.patterns.insert(to, pattern);
                }
                self.mark_edited();
            }
            SongPane::Arrangement => {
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
    }

    /// Open the tracker for the focused pattern, recording the arrangement anchor.
    pub(crate) fn open_tracker_for_selection(&mut self) {
        let selected = match self.song_focus {
            SongPane::Pool => self.selected_pool().map(|id| (id, None)),
            SongPane::Arrangement => self.song.as_ref().and_then(|song| {
                let id = *song.arrangement.get(self.arrangement_selection)?;
                Some((id, Some(self.arrangement_selection)))
            }),
        };
        if let Some((id, anchor)) = selected {
            super::super::tracker::open(self, id, anchor);
        }
    }
}
