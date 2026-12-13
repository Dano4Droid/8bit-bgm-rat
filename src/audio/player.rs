//! The playback engine behind the real backend, generic over a channel sink.
//!
//! `Sink` is the seam that owns pyxel's `RcSound`/`RcChannel` pair in production and a
//! recording fake in tests. Playback slices the compiled song once, sets one fresh sound
//! per channel, and only then starts all four channels, so a failure creates no
//! playback. Any `set`/`play` error disables playback and audition without panicking.

use crate::model::ids::{InstrumentId, ToneId};
use crate::model::library::Library;
use crate::tracker::CompiledSong;
use crate::tracker::compiled::CompiledChannel;
use crate::tracker::preview_channel;

use super::CHANNELS;
use super::StepPosition;
use super::position::{Playhead, TICKS_PER_SECOND};

/// The four channels' sound and transport operations.
pub(super) trait Sink {
    type Sound;

    fn sound(&mut self) -> Self::Sound;
    fn set(&mut self, sound: &mut Self::Sound, channel: &CompiledChannel) -> Result<(), String>;
    fn play(
        &mut self,
        channel: usize,
        sound: Self::Sound,
        start_secs: f32,
        looped: bool,
    ) -> Result<(), String>;
    fn stop(&mut self, channel: usize);
    /// Elapsed seconds of channel 0's current sound, including any start seek.
    fn position(&self) -> Option<f32>;
}

/// Playback and audition over a `Sink`.
pub(super) struct Player<S: Sink> {
    sink: S,
    playhead: Option<Playhead>,
    failure: Option<String>,
}

impl<S: Sink> Player<S> {
    pub(super) fn new(sink: S) -> Self {
        Self {
            sink,
            playhead: None,
            failure: None,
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
        for (channel, sound) in sounds.into_iter().enumerate() {
            if let Err(message) = self.sink.play(channel, sound, start_secs, looped) {
                self.fail(message);
                return;
            }
        }
        self.playhead = Some(Playhead::new(
            compiled,
            start_slot,
            end_slot,
            slice_start_tick,
            looped,
        ));
    }

    pub(super) fn stop(&mut self) {
        self.playhead = None;
        for channel in 0..CHANNELS {
            self.sink.stop(channel);
        }
    }

    pub(super) fn stop_preview(&mut self) {
        if self.playhead.is_none() {
            self.sink.stop(0);
        }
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
        if self.failure.is_some() {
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
        if let Err(message) = self.sink.set(&mut sound, &channel) {
            self.fail(message);
            return;
        }
        if let Err(message) = self.sink.play(0, sound, 0.0, false) {
            self.fail(message);
        }
    }

    /// Enter the error state: show the message, stop every channel, allow no new audio.
    fn fail(&mut self, message: String) {
        self.failure = Some(message);
        self.playhead = None;
        for channel in 0..CHANNELS {
            self.sink.stop(channel);
        }
    }
}

#[cfg(test)]
mod tests;
