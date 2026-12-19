//! SFX playback, loop toggling, playhead mapping, strip markers and audition.

use crate::model::step::Lane;
use crate::sfx::SfxService;

use super::super::app::App;
use super::super::playback::PlaybackKind;
use super::super::sfx::selected_voice;
use super::super::strip::{StepNote, StepView};

/// Marker slot order: SFX voice 0..3 maps to slots 0..3.
const MARKER_LANES: [Lane; 4] = [Lane::Melody, Lane::Bass, Lane::Sub, Lane::Reverb];

enum Prepared {
    Synced(crate::sfx::SyncedPlayback),
    Raw(crate::sfx::RawPlayback),
}

impl App {
    /// Whether the SFX MML transport is sounding.
    pub(crate) fn sfx_playback_active(&self) -> bool {
        self.sfx.is_some() && self.audio.mml_active()
    }

    /// The playhead row in grid-synced mode, mapped through the timing plan.
    pub(crate) fn sfx_playback_row(&self) -> Option<usize> {
        let sfx = self.sfx.as_ref()?;
        if !sfx.grid_synced() || !self.audio.mml_active() {
            return None;
        }
        let elapsed = self.audio.mml_elapsed()?;
        let plan = sfx.timing_plan()?;
        let total = plan.total_seconds();
        let elapsed = if self.sfx_ui.loop_enabled && total > 0.0 {
            elapsed.rem_euclid(total)
        } else {
            elapsed.min(total)
        };
        Some(plan.seconds_to_row(elapsed))
    }

    /// Strip markers for grid-synced SFX playback; stale/text playback suppresses them.
    pub(crate) fn sfx_step_view(&self) -> Option<StepView> {
        let row = self.sfx_playback_row()?;
        let sfx = self.sfx.as_ref()?;
        let mut lanes = Vec::with_capacity(MARKER_LANES.len());
        for (voice, lane) in MARKER_LANES.iter().enumerate() {
            let note = match sfx.sounding_pitch_at_row(voice, row) {
                Some(pitch) if (12..=71).contains(&pitch) => StepNote::Pitch((pitch - 12) as u8),
                _ => StepNote::Rest,
            };
            lanes.push((*lane, note));
        }
        Some(StepView {
            slot: 0,
            step: row,
            lanes,
        })
    }

    /// F5 / Enter on a note cell: Play or Stop the active SFX.
    pub(crate) fn toggle_sfx_playback(&mut self) {
        if self.sfx.is_none() {
            return;
        }
        if self.audio.mml_active() {
            self.stop_sfx_playback();
            return;
        }
        let synced = self.sfx.as_ref().is_some_and(SfxService::grid_synced);
        let prepared = if synced {
            let row = self.sfx_ui.grid_row;
            self.sfx
                .as_ref()
                .expect("sfx active")
                .prepare_synced_playback(row)
                .map(Prepared::Synced)
        } else {
            self.sfx
                .as_ref()
                .expect("sfx active")
                .prepare_raw_playback()
                .map(Prepared::Raw)
        };
        let prepared = match prepared {
            Ok(prepared) => prepared,
            Err(error) => {
                self.set_status(error.message());
                return;
            }
        };
        // One transport at a time: a new start silences any sounding audition.
        self.audio.stop_preview();
        match prepared {
            Prepared::Synced(playback) => self.audio.play_mml_synced(
                &playback.voices,
                playback.start_seconds,
                playback.total_seconds,
                self.sfx_ui.loop_enabled,
            ),
            Prepared::Raw(playback) => self.audio.play_mml_raw(
                &playback.voices,
                playback.total_seconds,
                self.sfx_ui.loop_enabled,
            ),
        }
        self.playing = PlaybackKind::Stopped;
        self.step_view = self.sfx_step_view();
        self.markers.clear();
        self.status.clear();
    }

    /// F6: runtime-only loop toggle. Synced playback changes at the pass boundary;
    /// stale/text playback restarts from the start with the new flag while active.
    pub(crate) fn toggle_sfx_loop(&mut self) {
        if self.sfx.is_none() {
            return;
        }
        let looped = !self.sfx_ui.loop_enabled;
        self.sfx_ui.loop_enabled = looped;
        if !self.audio.mml_active() {
            self.status.clear();
            return;
        }
        let synced = self.sfx.as_ref().is_some_and(SfxService::grid_synced);
        if synced {
            self.audio.set_looped(looped);
        } else {
            let prepared = match self
                .sfx
                .as_ref()
                .expect("sfx active")
                .prepare_raw_playback()
            {
                Ok(prepared) => prepared,
                Err(error) => {
                    self.set_status(error.message());
                    return;
                }
            };
            self.audio.stop();
            self.audio
                .play_mml_raw(&prepared.voices, prepared.total_seconds, looped);
            self.markers.clear();
            self.step_view = None;
        }
        self.status.clear();
    }

    /// Stop the SFX transport and clear playhead/marker feedback.
    pub(crate) fn stop_sfx_playback(&mut self) {
        self.audio.stop();
        self.playing = PlaybackKind::Stopped;
        self.step_view = None;
        self.markers.clear();
        self.status.clear();
    }

    /// Audition one written pitch for the selected voice's effective `@`.
    pub(crate) fn sfx_audition_note(&mut self, pitch: u8) {
        let Some(sfx) = self.sfx.as_ref() else {
            return;
        };
        let voice = selected_voice(self);
        let tone = sfx.audition_tone(voice, self.sfx_ui.grid_row);
        self.audio.audition_sfx_note(pitch, tone);
    }
}
