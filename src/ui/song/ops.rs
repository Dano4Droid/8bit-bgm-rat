//! Song-page pool operations: pattern editing, pane selection and Generate hand-off.

use crate::model::ids::PatternId;
use crate::model::note::SONG_SPEEDS;
use crate::model::song::{PATTERN_STEPS, Pattern};
use crate::model::step::Step;

use super::super::app::App;
use super::super::dialog::{Dialog, TextAction};
use super::super::format::move_selection;
use super::super::operations::{
    ConfirmFlags, OperationError, OperationOutput, OperationRequest, execute,
};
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

    /// Delete a pool pattern through the operation layer. Only valid for a
    /// pattern no arrangement slot references; the referenced case goes
    /// through the confirm dialog into [`Self::delete_pattern_confirmed`].
    pub(crate) fn delete_pattern(&mut self, id: PatternId) {
        self.delete_pattern_flagged(id, ConfirmFlags::none());
    }

    /// Delete a pool pattern the user confirmed in a dialog, through the
    /// operation layer with the `confirm` flag set.
    pub(crate) fn delete_pattern_confirmed(&mut self, id: PatternId) {
        self.delete_pattern_flagged(id, ConfirmFlags::confirmed());
    }

    /// Run the delete operation, then apply the UI-only selection fixes the
    /// operation deliberately does not own. A missing pattern is a silent
    /// no-op here: prompt and selection only ever hold live ids, matching the
    /// previous handler's early return.
    fn delete_pattern_flagged(&mut self, id: PatternId, flags: ConfirmFlags) {
        match execute(
            self,
            OperationRequest::DeletePattern {
                pattern_id: id,
                flags,
            },
        ) {
            Ok(OperationOutput::PatternDeleted { .. }) => {
                self.repair_after_pattern_deleted(id);
            }
            Ok(_) => {}
            Err(OperationError::NotFound { .. }) => {}
            Err(error) => self.set_status(error.to_string()),
        }
    }

    /// UI-only follow-up after a pattern deletion (handler or API drain):
    /// a dangling pool selection falls back to the first pattern and the
    /// arrangement selection clamps into range. The operation layer owns
    /// the document change; this owns the view state, as before.
    pub(crate) fn repair_after_pattern_deleted(&mut self, id: PatternId) {
        if self.pool_selection == Some(id) {
            self.pool_selection = self
                .song
                .as_ref()
                .and_then(|song| song.patterns.first())
                .map(|pattern| pattern.id);
        }
        let len = self.song.as_ref().map_or(0, |song| song.arrangement.len());
        self.arrangement_selection = self.arrangement_selection.min(len.saturating_sub(1));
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

    /// Rename a pool pattern through the operation layer: one undo snapshot,
    /// then the name write and dirty mark, all owned by the operation.
    ///
    /// The prompt contract stays here: an unchanged name, or a pattern that
    /// is already gone, closes the prompt with no snapshot and no dirty flag;
    /// a validation failure keeps it open with the message as its inline error.
    pub(crate) fn rename_pattern(&mut self, id: PatternId, value: &str) -> bool {
        match execute(
            self,
            OperationRequest::RenamePattern {
                pattern_id: id,
                name: value.to_owned(),
            },
        ) {
            Ok(OperationOutput::PatternRenamed { changed, .. }) => {
                if changed {
                    self.set_status("Renamed");
                }
                true
            }
            Ok(_) => true,
            Err(OperationError::NotFound { .. }) => true,
            Err(error) => {
                self.set_status(error.to_string());
                false
            }
        }
    }

    /// Cycle the song-default tempo by one allowed value (`t` forward,
    /// `Shift+T` backward), wrapping at both ends of `SONG_SPEEDS`.
    ///
    /// Only the generator speed changes: one undo snapshot, the stored
    /// preset cleared to manual, the song marked edited, a transient
    /// `BPM <bpm>` status set after the mark, and a running song transport
    /// stopped and left stopped. Patterns, origins, overrides, the
    /// arrangement and the play range are never rewritten, so inherited
    /// patterns follow the new default while explicit overrides keep their
    /// tempo. A current speed outside `SONG_SPEEDS` follows the generator
    /// tempo row's index-0 fallback.
    pub(crate) fn cycle_song_bpm(&mut self, delta: i32) {
        let Some(song) = self.song.as_ref() else {
            return;
        };
        let next_speed =
            super::super::format::cycle_value(song.generator.speed, &SONG_SPEEDS, delta);
        let bpm = super::super::tracker::bpm(next_speed);
        self.push_undo();
        let Some(song) = self.song.as_mut() else {
            return;
        };
        song.generator.speed = next_speed;
        song.generator.preset = None;
        self.mark_edited();
        self.stop_playback_if_song();
        self.set_status(format!("BPM {bpm}"));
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
            SongPane::Arrangement => self.move_arrangement_slot(delta),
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
