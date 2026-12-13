//! The real backend: our own four `RcSound`s played on pyxel's four `RcChannel`s.
//!
//! The global sound bank is never touched. Every lock is poison-safe, and neither
//! `Sound::set` nor `Channel::play` is unwrapped: their `Result` travels back to the
//! player, which turns it into the audio error state.

use std::sync::{Mutex, MutexGuard, PoisonError};

use pyxel::{RcChannel, RcSound, Sound};

use crate::tracker::compiled::CompiledChannel;

use super::CHANNELS;
use super::player::Sink;

pub(super) struct PyxelSink {
    channels: [RcChannel; CHANNELS],
}

impl PyxelSink {
    /// Grab pyxel's four channels as shared handles. The global guard is released first
    /// so no channel lock is ever taken while it is held.
    pub(super) fn new() -> Self {
        let guard = pyxel::channels();
        let channels = std::array::from_fn(|index| guard[index].clone());
        drop(guard);
        Self { channels }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Sink for PyxelSink {
    type Sound = RcSound;

    fn sound(&mut self) -> RcSound {
        Sound::new()
    }

    fn set(&mut self, sound: &mut RcSound, channel: &CompiledChannel) -> Result<(), String> {
        lock(sound).set(
            &channel.notes,
            &channel.tone,
            &channel.volume,
            &channel.effect,
            u16::from(channel.speed),
        )
    }

    fn play(
        &mut self,
        channel: usize,
        sound: RcSound,
        start_secs: f32,
        looped: bool,
    ) -> Result<(), String> {
        lock(&self.channels[channel]).play(vec![sound], Some(start_secs), looped, false)
    }

    fn stop(&mut self, channel: usize) {
        lock(&self.channels[channel]).stop();
    }

    fn position(&self) -> Option<f32> {
        lock(&self.channels[0])
            .play_position()
            .map(|(_sound, seconds)| seconds)
    }
}
