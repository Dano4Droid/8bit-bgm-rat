//! Song and tracker transport: compiling, starting/stopping and the step view.
//!
//! One transport at a time. The song range passes no slice offset or seek; the tracker
//! compiles its pattern as a one-slot arrangement and passes the `<<` row's tick as
//! `slice_start_tick` with the cursor step's offset relative to it as `seek_tick`.

use crate::audio::StepPosition;
use crate::model::ids::PatternId;
use crate::model::song::{PATTERN_STEPS, Song};
use crate::model::step::Lane;

use super::app::App;
use super::operations::{OperationRequest, execute};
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

    /// Whether any playback (song, tracker or SFX MML) is running.
    pub(crate) fn is_playing(&self) -> bool {
        if self.sfx.is_some() {
            self.audio.mml_active()
        } else {
            self.audio.position().is_some()
        }
    }

    /// The status-line BPM for the active playback context.
    ///
    /// Song playback resolves the arrangement pattern at the playhead slot
    /// through that slot's own steps to the playhead step; tracker playback
    /// resolves the open tracker pattern and preview playback the stored
    /// preview pattern, each regardless of the arrangement. Stopped resolves
    /// arrangement slot 0 step 0, falling back to the song default when the
    /// arrangement is empty, the slot is out of range, or its pattern is
    /// missing. No open song shows `-`.
    pub(crate) fn effective_bpm(&self) -> String {
        let Some(song) = self.song.as_ref() else {
            return "-".to_owned();
        };
        let position = self
            .audio
            .position()
            .unwrap_or(StepPosition { slot: 0, step: 0 });
        let pattern = match self.playing {
            PlaybackKind::Song => song
                .arrangement
                .get(position.slot)
                .and_then(|id| song.pattern(*id)),
            PlaybackKind::Tracker => self
                .tracker
                .as_ref()
                .and_then(|tracker| song.pattern(tracker.pattern_id)),
            PlaybackKind::Preview => self.preview.as_ref().map(|preview| &preview.pattern),
            PlaybackKind::Stopped => song.arrangement.first().and_then(|id| song.pattern(*id)),
        };
        let step = match self.playing {
            PlaybackKind::Stopped => 0,
            _ => position.step,
        };
        let speed = pattern.map_or(song.generator.speed, |pattern| {
            super::tracker::effective_timing(song, pattern, step).0
        });
        super::tracker::bpm(speed).to_string()
    }

    /// Flip the song's loop setting. A running song transport picks the change
    /// up at the next pass boundary — turning loop off lets the current pass
    /// finish and then stop, turning it on loops again — while the tracker and
    /// preview transports keep their own always-looping playback untouched.
    pub(crate) fn toggle_song_looping(&mut self) {
        // The loop flag is a document field: the operation flips it with
        // the dirty-without-undo carve-out. With no open song there is
        // nothing to flip (the app always opens a song, so this is only
        // a defensive guard for hand-built test states).
        let Some(looping) = self.song.as_ref().map(|song| song.playback.looping) else {
            return;
        };
        if let Err(error) = execute(self, OperationRequest::SetSongLooping { looping: !looping }) {
            self.set_status(error.message());
        }
    }

    /// Play the song from `play_start` to `play_end`, or stop it if it is playing.
    pub(crate) fn toggle_song_transport(&mut self) {
        if self.is_playing() {
            let _ = execute(self, OperationRequest::StopPlayback);
            return;
        }
        match execute(self, OperationRequest::StartSongPlayback) {
            // Focusing the pool pane is a UI-handler effect of starting.
            Ok(_) => self.song_focus = super::song::SongPane::Pool,
            Err(error) => self.set_status(error.message()),
        }
    }

    /// Toggle the tracker's one-pattern loop.
    pub(crate) fn toggle_tracker_transport(&mut self) {
        if self.is_playing() {
            let _ = execute(self, OperationRequest::StopPlayback);
            return;
        }
        if let Err(error) = execute(self, OperationRequest::StartTrackerPlayback) {
            self.set_status(error.message());
        }
    }

    /// Stop whatever is playing; a tracker stop snaps the cursor to the last played row.
    pub(crate) fn stop_transport(&mut self) {
        let was_tracker = self.playing == PlaybackKind::Tracker;
        self.audio.stop();
        self.playing = PlaybackKind::Stopped;
        self.step_view = None;
        self.preview = None;
        if self.sfx.is_some() {
            self.markers.clear();
        }
        if was_tracker
            && let Some(tracker) = self.tracker.as_mut()
            && let Some(row) = tracker.last_played_row.take()
        {
            tracker.cursor_step = row.min(PATTERN_STEPS - 1);
        }
    }

    /// Stop the transport when a regeneration made the audio it already
    /// compiled stale for `pattern_id`: the tracker loop of that pattern, or
    /// a song transport whose arrangement references it (a regenerated
    /// pattern, or a newly generated one inserted into the arrangement). A
    /// stopped transport, a library preview and playback of any other
    /// pattern keep their compiled audio, so they are left running.
    pub(crate) fn stop_playback_if_pattern_regenerated(&mut self, pattern_id: PatternId) {
        let affected = match self.playing {
            PlaybackKind::Tracker => self
                .tracker
                .as_ref()
                .is_some_and(|tracker| tracker.pattern_id == pattern_id),
            PlaybackKind::Song => self
                .song
                .as_ref()
                .is_some_and(|song| song.arrangement.contains(&pattern_id)),
            PlaybackKind::Stopped | PlaybackKind::Preview => false,
        };
        if affected {
            self.stop_transport();
        }
    }

    /// Stop the song or tracker transport when a whole-song generation
    /// replaces the pool and arrangement it compiled. A library preview
    /// sounds a temporary pattern of its own, so it is left running.
    pub(crate) fn stop_playback_if_song_replaced(&mut self) {
        if matches!(self.playing, PlaybackKind::Song | PlaybackKind::Tracker) {
            self.stop_transport();
        }
    }

    /// Rebuild the strip's step view and the tracker playhead from the playhead.
    pub(crate) fn refresh_playback_view(&mut self) {
        if self.sfx.is_some() {
            self.playing = PlaybackKind::Stopped;
            self.step_view = self.sfx_step_view();
            if self.step_view.is_none() {
                self.markers.clear();
            }
            return;
        }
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
