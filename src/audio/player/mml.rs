//! MML transport and SFX note audition on the generic player.

use super::{Player, Sink};
use crate::audio::{CHANNELS, MmlMode};

/// One stored MML transport: the played strings plus its playback contract.
pub(super) struct MmlPlayback {
    pub(super) mode: MmlMode,
    pub(super) voices: Vec<String>,
    pub(super) looped: bool,
}

impl<S: Sink> Player<S> {
    /// Play prepared grid-synced MML voices from `start_secs`. Pyxel derives the
    /// finite length from the padded MML itself; `_total_secs` stays in the seam
    /// signature for backends (silent, recording) that need the contract total.
    pub(crate) fn play_mml_synced(
        &mut self,
        voices: &[String],
        start_secs: f64,
        _total_secs: f64,
        looped: bool,
    ) {
        self.play_mml(MmlMode::Synced, voices, start_secs as f32, looped);
    }

    /// Play raw MML voice texts from the beginning. The optional finite total is
    /// not needed by Pyxel's own MML duration; `_total_secs` serves the seam contract.
    pub(crate) fn play_mml_raw(
        &mut self,
        voices: &[String],
        _total_secs: Option<f64>,
        looped: bool,
    ) {
        self.play_mml(MmlMode::Raw, voices, 0.0, looped);
    }

    fn play_mml(&mut self, mode: MmlMode, voices: &[String], start_secs: f32, looped: bool) {
        if self.failure.is_some() {
            return;
        }
        self.sounds.clear();
        self.playhead = None;
        self.mml = None;
        for channel in 0..CHANNELS {
            self.sink.stop(channel);
        }
        let voices: Vec<String> = voices.to_vec();
        if voices.is_empty() {
            return;
        }
        if !self.start_mml_voices(&voices, start_secs, looped) {
            return;
        }
        self.mml = Some(MmlPlayback {
            mode,
            voices,
            looped,
        });
    }

    fn start_mml_voices(&mut self, voices: &[String], start_secs: f32, looped: bool) -> bool {
        for (channel, code) in voices.iter().enumerate() {
            if let Err(message) = self.sink.play_mml(channel, code, start_secs, looped) {
                self.fail(message);
                return false;
            }
        }
        true
    }

    pub(crate) fn mml_active(&self) -> bool {
        self.mml
            .as_ref()
            .is_some_and(|mml| self.channel_elapsed(mml).is_some())
    }

    pub(crate) fn mml_elapsed(&self) -> Option<f64> {
        self.mml.as_ref().and_then(|mml| self.channel_elapsed(mml))
    }

    /// Elapsed seconds of the first active MML channel (all padded synced channels
    /// run in lockstep).
    fn channel_elapsed(&self, mml: &MmlPlayback) -> Option<f64> {
        (0..mml.voices.len())
            .filter_map(|channel| self.sink.mml_position(channel))
            .map(f64::from)
            .reduce(f64::max)
    }

    /// Change looping. Synced playback replays the same prepared voices from the
    /// current position with the new flag (taking effect at the pass end); raw
    /// playback restarts from the start with the new flag while active.
    pub(crate) fn set_mml_looped(&mut self, looped: bool) {
        let Some(mml) = self.mml.as_ref() else {
            return;
        };
        if mml.looped == looped || mml.voices.is_empty() {
            return;
        }
        let mode = mml.mode;
        let voices = mml.voices.clone();
        match mode {
            MmlMode::Synced => {
                let Some(elapsed) = self.channel_elapsed(mml) else {
                    return;
                };
                if !self.start_mml_voices(&voices, elapsed as f32, looped) {
                    return;
                }
                if let Some(mml) = self.mml.as_mut() {
                    mml.looped = looped;
                }
            }
            MmlMode::Raw => {
                let active = self.mml_active();
                if let Some(mml) = self.mml.as_mut() {
                    mml.looped = looped;
                }
                if !active {
                    return;
                }
                for channel in 0..CHANNELS {
                    self.sink.stop(channel);
                }
                for (channel, code) in voices.iter().enumerate() {
                    if let Err(message) = self.sink.play_mml(channel, code, 0.0, looped) {
                        self.fail(message);
                        return;
                    }
                }
            }
        }
    }

    /// Audition one written pitch through Pyxel's tone bank on the reserved channel.
    pub(crate) fn audition_sfx_note(&mut self, pitch: u8, tone: u32) {
        if self.failure.is_some() || self.audition_failed {
            return;
        }
        let Some(code) = crate::sfx::note_audition_mml(pitch, tone) else {
            return;
        };
        if self.sink.play_mml_preview(&code).is_err() {
            self.fail_audition();
        }
    }
}
