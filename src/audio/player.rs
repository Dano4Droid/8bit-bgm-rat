//! The playback engine behind the real backend, generic over a channel sink.
//!
//! `Sink` is the seam that owns pyxel's `RcSound`/`RcChannel` pair in production and a
//! recording fake in tests. Playback slices the compiled song once, sets one fresh sound
//! per transport channel, and only then starts all four channels, so a failure creates no
//! playback. Audition plays on a reserved channel through dedicated preview methods that
//! never address a transport channel. MML transport shares the four transport channels;
//! only one transport runs at a time. A transport `set`/`play` error disables everything;
//! an audition error disables only further auditions, leaving the transport untouched.

use crate::model::ids::{InstrumentId, ToneId};
use crate::model::library::Library;
use crate::tracker::CompiledSong;
use crate::tracker::compiled::CompiledChannel;
use crate::tracker::preview_channel;

use super::CHANNELS;
use super::StepPosition;
use super::position::{Playhead, TICKS_PER_SECOND};

mod mml;

/// Transport channel operations plus the reserved audition channel.
pub(super) trait Sink {
    type Sound: Clone;

    fn sound(&mut self) -> Self::Sound;
    fn set(&mut self, sound: &mut Self::Sound, channel: &CompiledChannel) -> Result<(), String>;
    fn play(
        &mut self,
        channel: usize,
        sound: Self::Sound,
        start_secs: f32,
        looped: bool,
    ) -> Result<(), String>;
    /// Play one MML string on a transport channel from `start_secs`.
    fn play_mml(
        &mut self,
        channel: usize,
        code: &str,
        start_secs: f32,
        looped: bool,
    ) -> Result<(), String>;
    fn stop(&mut self, channel: usize);
    /// Play a one-note audition on the reserved audition channel.
    fn play_preview(&mut self, sound: Self::Sound) -> Result<(), String>;
    /// Play one MML audition string on the reserved audition channel.
    fn play_mml_preview(&mut self, code: &str) -> Result<(), String>;
    /// Stop the reserved audition channel; never touches a transport channel.
    fn stop_preview(&mut self);
    /// Elapsed seconds of channel 0's current sound, including any start seek.
    fn position(&self) -> Option<f32>;
    /// Elapsed seconds of one transport channel's current sound while playing.
    fn mml_position(&self, channel: usize) -> Option<f32>;
}

/// Playback and audition over a `Sink`.
pub(super) struct Player<S: Sink> {
    sink: S,
    /// The transport sounds last played, retained so `set_looped` can replay
    /// the same slice from the current position with the new loop flag.
    sounds: Vec<S::Sound>,
    playhead: Option<Playhead>,
    /// Active MML transport, if any; mutually exclusive with the compiled transport.
    mml: Option<mml::MmlPlayback>,
    failure: Option<String>,
    /// An audition error disables further auditions only; the transport keeps playing.
    audition_failed: bool,
}

impl<S: Sink> Player<S> {
    pub(super) fn new(sink: S) -> Self {
        Self {
            sink,
            sounds: Vec::new(),
            playhead: None,
            mml: None,
            failure: None,
            audition_failed: false,
        }
    }

    pub(super) fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    /// Play a slot range: the seam passes no slice offset and no seek.
    pub(super) fn play_slots(
        &mut self,
        compiled: &CompiledSong,
        start_slot: usize,
        end_slot: usize,
        looped: bool,
    ) {
        self.play(compiled, start_slot, end_slot, 0, 0, looped);
    }

    /// Play `start_slot..=end_slot` from `slice_start_tick`, seeking `seek_tick` into it.
    pub(super) fn play(
        &mut self,
        compiled: &CompiledSong,
        start_slot: usize,
        end_slot: usize,
        slice_start_tick: usize,
        seek_tick: usize,
        looped: bool,
    ) {
        if self.failure.is_some() {
            return;
        }
        let channels = compiled.slice(start_slot, end_slot, slice_start_tick);
        let mut sounds = Vec::with_capacity(CHANNELS);
        for channel in &channels {
            let mut sound = self.sink.sound();
            if let Err(message) = self.sink.set(&mut sound, channel) {
                self.fail(message);
                return;
            }
            sounds.push(sound);
        }
        let start_secs = (seek_tick as f64 / TICKS_PER_SECOND) as f32;
        for (channel, sound) in sounds.iter().enumerate() {
            if let Err(message) = self.sink.play(channel, sound.clone(), start_secs, looped) {
                self.fail(message);
                return;
            }
        }
        self.mml = None;
        self.sounds = sounds;
        self.playhead = Some(Playhead::new(
            compiled,
            start_slot,
            end_slot,
            slice_start_tick,
            looped,
        ));
    }

    /// Change looping mid-playback. The backend captured its loop flag when the
    /// slice started and pyxel offers no setter, so the retained transport
    /// sounds are replayed from the current position with the new flag; the
    /// audition channel is never touched. A no-op when nothing is playing, when
    /// the flag is unchanged, or when the slice already ended.
    pub(super) fn set_looped(&mut self, looped: bool) {
        if self.failure.is_some() {
            return;
        }
        let Some(playhead) = self.playhead.as_ref() else {
            self.set_mml_looped(looped);
            return;
        };
        if playhead.looped() == looped || self.sounds.is_empty() {
            return;
        }
        let Some(secs) = self.sink.position() else {
            return;
        };
        for channel in 0..self.sounds.len() {
            let sound = self.sounds[channel].clone();
            if let Err(message) = self.sink.play(channel, sound, secs, looped) {
                self.fail(message);
                return;
            }
        }
        if let Some(playhead) = self.playhead.as_mut() {
            playhead.set_looped(looped, f64::from(secs));
        }
    }

    pub(super) fn stop(&mut self) {
        self.sounds.clear();
        self.playhead = None;
        self.mml = None;
        for channel in 0..CHANNELS {
            self.sink.stop(channel);
        }
    }

    pub(super) fn stop_preview(&mut self) {
        self.sink.stop_preview();
    }

    pub(super) fn position(&self) -> Option<StepPosition> {
        let playhead = self.playhead.as_ref()?;
        playhead.locate(f64::from(self.sink.position()?))
    }

    pub(super) fn preview_note(&mut self, note: u8, tone: ToneId, library: &Library) {
        self.preview(note, tone, None, library);
    }

    pub(super) fn preview_instrument(
        &mut self,
        note: u8,
        instrument: InstrumentId,
        tone: ToneId,
        library: &Library,
    ) {
        self.preview(note, tone, Some(instrument), library);
    }

    fn preview(
        &mut self,
        note: u8,
        tone: ToneId,
        instrument: Option<InstrumentId>,
        library: &Library,
    ) {
        if self.failure.is_some() || self.audition_failed {
            return;
        }
        let instrument = match instrument {
            Some(id) => match library.instrument(id) {
                Some(instrument) => Some(instrument),
                None => return,
            },
            None => None,
        };
        let Ok(channel) = preview_channel(library, tone, note, instrument) else {
            return;
        };
        let mut sound = self.sink.sound();
        if self.sink.set(&mut sound, &channel).is_err() {
            self.fail_audition();
            return;
        }
        if self.sink.play_preview(sound).is_err() {
            self.fail_audition();
        }
    }

    /// Enter the error state: show the message, stop every channel, allow no new audio.
    fn fail(&mut self, message: String) {
        self.failure = Some(message);
        self.sounds.clear();
        self.playhead = None;
        self.mml = None;
        for channel in 0..CHANNELS {
            self.sink.stop(channel);
        }
        self.sink.stop_preview();
    }

    /// Audition-scoped error: silence the audition channel and allow no new auditions,
    /// leaving the transport's channels and playhead untouched.
    fn fail_audition(&mut self) {
        self.audition_failed = true;
        self.sink.stop_preview();
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod mml_tests;
