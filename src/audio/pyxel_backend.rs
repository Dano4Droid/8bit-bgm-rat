//! The real backend: our own `RcSound`s played on pyxel's transport `RcChannel`s plus a
//! reserved fifth channel for auditions.
//!
//! The global sound bank is never touched. Every lock is poison-safe, and neither
//! `Sound::set` nor `Channel::play` is unwrapped: their `Result` travels back to the
//! player, which turns it into the audio error state.

use std::sync::{Mutex, MutexGuard, PoisonError};

use pyxel::{Channel, RcChannel, RcSound, Sound};

use crate::tracker::compiled::CompiledChannel;

use super::CHANNELS;
use super::player::Sink;

pub(super) struct PyxelSink {
    channels: [RcChannel; CHANNELS],
    /// The reserved audition channel, pushed onto pyxel's global pool at init so the
    /// mixer renders voices beyond the four transport channels.
    audition: RcChannel,
}

impl PyxelSink {
    /// Push one extra channel onto pyxel's global pool and grab shared handles to the
    /// four transport channels and the reserved audition channel. The push happens
    /// before the transport handles are cloned. The global guard is released first so
    /// no channel lock is ever taken while it is held.
    pub(super) fn new() -> Self {
        let mut guard = pyxel::channels();
        let channel = Channel::new();
        let audition = channel.clone();
        guard.push(channel);
        let channels = std::array::from_fn(|index| guard[index].clone());
        drop(guard);
        Self { channels, audition }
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

    fn play_mml(
        &mut self,
        channel: usize,
        code: &str,
        start_secs: f32,
        looped: bool,
    ) -> Result<(), String> {
        lock(&self.channels[channel]).play_mml(code, Some(start_secs), looped, false)
    }

    fn stop(&mut self, channel: usize) {
        lock(&self.channels[channel]).stop();
    }

    fn play_preview(&mut self, sound: RcSound) -> Result<(), String> {
        lock(&self.audition).play(vec![sound], Some(0.0), false, false)
    }

    fn play_mml_preview(&mut self, code: &str) -> Result<(), String> {
        lock(&self.audition).play_mml(code, Some(0.0), false, false)
    }

    fn stop_preview(&mut self) {
        lock(&self.audition).stop();
    }

    fn position(&self) -> Option<f32> {
        lock(&self.channels[0])
            .play_position()
            .map(|(_sound, seconds)| seconds)
    }

    fn mml_position(&self, channel: usize) -> Option<f32> {
        lock(&self.channels[channel])
            .play_position()
            .map(|(_sound, seconds)| seconds)
    }
}
