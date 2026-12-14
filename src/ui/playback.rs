//! Song and tracker transport: compiling, starting/stopping and the step view.
//!
//! One transport at a time. The song range passes no slice offset or seek; the tracker
//! compiles its pattern as a one-slot arrangement and passes the `<<` row's tick as
//! `slice_start_tick` with the cursor step's offset relative to it as `seek_tick`.

use crate::audio::StepPosition;
use crate::model::song::{PATTERN_STEPS, Song};
use crate::model::step::Lane;
use crate::tracker::compile::compile;

use super::app::App;
use super::strip::{StepNote, StepView};

/// What the transport is playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackKind {
    Stopped,
    Song,
    Tracker,
    Preview,
}

impl App {
    /// The current playhead position, if the transport is running.
    pub(crate) fn transport_position(&self) -> Option<StepPosition> {
        self.audio.position()
    }

    /// Whether any playback (song or tracker) is running.
    pub(crate) fn is_playing(&self) -> bool {
        self.audio.position().is_some()
    }

    /// Play the song from `play_start` to `play_end`, or stop it if it is playing.
    pub(crate) fn toggle_song_transport(&mut self) {
        if self.is_playing() {
            self.stop_transport();
            return;
        }
        let Some(song) = self.song.as_ref() else {
            self.set_status("open a song to play");
            return;
        };
        if song.arrangement.is_empty() {
            self.set_status("the arrangement has no slots");
            return;
        }
        match compile(song) {
            Ok(compiled) => {
                let len = song.arrangement.len();
                let start = song.playback.play_start.min(len - 1);
                let end = song.playback.play_end.min(len - 1).max(start);
                self.audio
                    .play(&compiled, start, end, 0, 0, song.playback.looping);
                self.playing = PlaybackKind::Song;
                self.song_focus = super::song::SongPane::Pool;
            }
            Err(error) => self.set_status(error.to_string()),
        }
    }

    /// Toggle the tracker's one-pattern loop.
    pub(crate) fn toggle_tracker_transport(&mut self) {
        if self.is_playing() {
            self.stop_transport();
            return;
        }
        let Some(tracker) = self.tracker.as_ref() else {
            return;
        };
        let pattern_id = tracker.pattern_id;
        let cursor = tracker.cursor_step.min(PATTERN_STEPS - 1);
        let slice_row = tracker
            .start_row
            .map_or(0, |start| start.min(cursor).min(PATTERN_STEPS - 1));
        let Some(song) = self.song.as_ref() else {
            return;
        };
        let Some(pattern) = song.pattern(pattern_id) else {
            self.set_status("the pattern is missing");
            return;
        };
        let mut one_bar = song.clone();
        one_bar.patterns = vec![pattern.clone()];
        one_bar.arrangement = vec![pattern.id];
        one_bar.playback.play_start = 0;
        one_bar.playback.play_end = 0;
        match compile(&one_bar) {
            Ok(compiled) => {
                let start_tick = compiled
                    .step_tick_offsets
                    .get(slice_row)
                    .copied()
                    .unwrap_or(0);
                let cursor_tick = compiled
                    .step_tick_offsets
                    .get(cursor)
                    .copied()
                    .unwrap_or(start_tick);
                let seek = cursor_tick.saturating_sub(start_tick);
                self.audio.play(&compiled, 0, 0, start_tick, seek, true);
                self.playing = PlaybackKind::Tracker;
                if let Some(tracker) = self.tracker.as_mut() {
                    tracker.last_played_row = Some(cursor);
                }
            }
            Err(error) => self.set_status(error.to_string()),
        }
    }

    /// Stop whatever is playing; a tracker stop snaps the cursor to the last played row.
    pub(crate) fn stop_transport(&mut self) {
        let was_tracker = self.playing == PlaybackKind::Tracker;
        self.audio.stop();
        self.playing = PlaybackKind::Stopped;
        self.step_view = None;
        self.preview = None;
        if was_tracker
            && let Some(tracker) = self.tracker.as_mut()
            && let Some(row) = tracker.last_played_row.take()
        {
            tracker.cursor_step = row.min(PATTERN_STEPS - 1);
        }
    }

    /// Rebuild the strip's step view and the tracker playhead from the playhead.
    pub(crate) fn refresh_playback_view(&mut self) {
        let Some(position) = self.transport_position() else {
            if self.playing != PlaybackKind::Stopped {
                self.playing = PlaybackKind::Stopped;
            }
            self.step_view = None;
            return;
        };
        let Some(song) = self.song.as_ref() else {
            self.step_view = None;
            return;
        };
        self.step_view = if self.playing == PlaybackKind::Tracker {
            self.tracker
                .as_ref()
                .and_then(|tracker| step_view_pattern(song, tracker.pattern_id, position.step))
        } else if self.playing == PlaybackKind::Preview {
            self.preview
                .as_ref()
                .and_then(|preview| step_view_preview(&preview.pattern, position.step))
        } else {
            step_view(song, position)
        };
        if self.playing == PlaybackKind::Tracker
            && let Some(tracker) = self.tracker.as_mut()
        {
            tracker.last_played_row = Some(position.step.min(PATTERN_STEPS - 1));
        }
        if self.playing == PlaybackKind::Song {
            let last = song.arrangement.len().saturating_sub(1);
            self.arrangement_selection = position.slot.min(last);
        }
    }
}

/// Resolve the lanes the step view publishes for one playhead position.
pub(crate) fn step_view(song: &Song, position: StepPosition) -> Option<StepView> {
    let pattern_id = *song.arrangement.get(position.slot)?;
    let pattern = song.pattern(pattern_id)?;
    let step = pattern.steps.get(position.step)?;
    let layout = pattern.layout.unwrap_or(song.generator.layout);
    let lanes = Lane::ALL
        .into_iter()
        .filter(|lane| layout.is_active(*lane))
        .map(|lane| (lane, step_note(step.lane(lane).note)))
        .collect();
    Some(StepView {
        slot: position.slot,
        step: position.step,
        lanes,
    })
}

/// The step view for a preview's temporary pattern.
fn step_view_preview(pattern: &crate::model::song::Pattern, step: usize) -> Option<StepView> {
    let row = pattern.steps.get(step)?;
    let layout = pattern.layout.unwrap_or_default();
    let lanes = Lane::ALL
        .into_iter()
        .filter(|lane| layout.is_active(*lane))
        .map(|lane| (lane, step_note(row.lane(lane).note)))
        .collect();
    Some(StepView {
        slot: 0,
        step,
        lanes,
    })
}

/// The step view for one pattern's step, used by the tracker's one-slot loop.
pub(crate) fn step_view_pattern(
    song: &Song,
    pattern_id: crate::model::ids::PatternId,
    step: usize,
) -> Option<StepView> {
    let pattern = song.pattern(pattern_id)?;
    let row = pattern.steps.get(step)?;
    let layout = pattern.layout.unwrap_or(song.generator.layout);
    let lanes = Lane::ALL
        .into_iter()
        .filter(|lane| layout.is_active(*lane))
        .map(|lane| (lane, step_note(row.lane(lane).note)))
        .collect();
    Some(StepView {
        slot: 0,
        step,
        lanes,
    })
}

fn step_note(note: crate::model::note::LaneNote) -> StepNote {
    match note {
        crate::model::note::LaneNote::Hold => StepNote::Hold,
        crate::model::note::LaneNote::Rest => StepNote::Rest,
        crate::model::note::LaneNote::Pitch(note) => StepNote::Pitch(note),
        crate::model::note::LaneNote::DrumKey(key) => StepNote::Drum(key.get()),
    }
}
