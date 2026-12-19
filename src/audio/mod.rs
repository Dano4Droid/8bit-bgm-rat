//! Audio seam: the `Audio` trait every caller uses, backend selection/init, and the
//! current playhead position.
//!
//! The real backend drives pyxel's four channels with the compiled song's slices; the
//! silent fallback (pyxel unavailable, init error/panic, or a runtime audio error) keeps
//! the playhead moving from a wall clock while playback and audition are no-ops.

mod player;
mod position;
mod pyxel_backend;
mod silent;

pub(crate) use position::TICKS_PER_SECOND;

use std::panic::UnwindSafe;
use std::sync::OnceLock;

use crate::model::ids::{InstrumentId, ToneId};
use crate::model::library::Library;
use crate::tracker::CompiledSong;

use player::Player;
use pyxel_backend::PyxelSink;
#[cfg(test)]
use silent::Clock;
use silent::SilentAudio;

/// The four pyxel channels the whole audio module works with.
pub(super) const CHANNELS: usize = 4;

/// Which playback contract an MML transport was started under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MmlMode {
    /// Prepared, equal-duration padded voices with a cursor start offset.
    Synced,
    /// Raw unpadded voices from the start with an optional finite total.
    Raw,
}

/// Playhead position inside the played slice: the slot being played and the step within
/// that slot (0-based, as the tracker grid numbers rows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepPosition {
    pub slot: usize,
    pub step: usize,
}

/// The single seam every audio caller uses (spec: Playback).
pub trait Audio {
    /// The status line's audio state. A fake backend may leave the default.
    fn state(&self) -> AudioState {
        AudioState::Unavailable
    }

    /// Update the audition library (tones and instruments only); backends without
    /// sound ignore it.
    fn set_library(&mut self, _library: &Library) {}

    fn preview_note(&mut self, note: u8, tone: ToneId);
    fn preview_instrument(&mut self, note: u8, instrument: InstrumentId, tone: ToneId);
    fn play(
        &mut self,
        compiled: &CompiledSong,
        start_slot: usize,
        end_slot: usize,
        slice_start_tick: usize,
        seek_tick: usize,
        looped: bool,
    );
    /// Change whether the running transport loops at the end of its slice.
    /// Takes effect at the next pass boundary; the current pass always plays
    /// out. A no-op when nothing is playing; backends without a transport
    /// ignore it.
    fn set_looped(&mut self, _looped: bool) {}
    /// Start grid-synced MML playback at `start_secs` for `total_secs`, looping when asked.
    fn play_mml_synced(
        &mut self,
        _voices: &[String],
        _start_secs: f64,
        _total_secs: f64,
        _looped: bool,
    ) {
    }
    /// Start raw text MML playback from the beginning; `total_secs` is `None` when unbounded.
    fn play_mml_raw(&mut self, _voices: &[String], _total_secs: Option<f64>, _looped: bool) {}
    /// Whether an MML transport is currently sounding.
    fn mml_active(&self) -> bool {
        false
    }
    /// Elapsed seconds from the MML sound start while active.
    fn mml_elapsed(&self) -> Option<f64> {
        None
    }
    /// Audition one written pitch through Pyxel's tone bank on the reserved channel.
    fn audition_sfx_note(&mut self, _pitch: u8, _tone: u32) {}
    fn stop(&mut self);
    fn stop_preview(&mut self);
    fn position(&self) -> Option<StepPosition>;
}

/// Whether the handle can make sound, for the status line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioState {
    /// The pyxel backend initialized and no runtime error has occurred.
    Ready,
    /// No audio backend is available; the silent fallback is in use.
    Unavailable,
    /// The backend reported an error and playback/audition are disabled.
    Failed(String),
}

enum Backend {
    Pyxel(Player<PyxelSink>),
    Silent(SilentAudio),
}

/// The audio handle: a working pyxel backend or the silent fallback.
pub struct AudioSystem {
    backend: Backend,
    /// Audition-only library subset: tone and instrument items, the only families
    /// preview resolves. The shell updates it whenever the open song's library changes;
    /// other families are dropped so that update stays a shallow copy.
    library: Library,
}

/// Initialize audio once per process; always returns a usable handle.
pub fn init() -> AudioSystem {
    static ATTEMPTED: OnceLock<()> = OnceLock::new();
    if ATTEMPTED.set(()).is_err() {
        // pyxel asserts on a second initialization, so a repeated call stays silent.
        return AudioSystem::silent();
    }
    start(|| pyxel::init(1, 1, None, None, None, None, None, None, Some(true)))
}

impl AudioSystem {
    /// The status line's audio state.
    pub fn state(&self) -> AudioState {
        match &self.backend {
            Backend::Pyxel(player) => match player.failure() {
                Some(message) => AudioState::Failed(message.to_string()),
                None => AudioState::Ready,
            },
            Backend::Silent(_) => AudioState::Unavailable,
        }
    }

    /// Replace the audition library, keeping only the tones and instruments preview
    /// resolves (vector order and first-match lookup semantics preserved).
    pub fn set_library(&mut self, library: &Library) {
        self.library = audition_library(library);
    }

    /// Play the song transport's slot range; the seam passes no slice offset or seek.
    pub fn play_slots(
        &mut self,
        compiled: &CompiledSong,
        start_slot: usize,
        end_slot: usize,
        looped: bool,
    ) {
        match &mut self.backend {
            Backend::Pyxel(player) => player.play_slots(compiled, start_slot, end_slot, looped),
            Backend::Silent(audio) => audio.play(compiled, start_slot, end_slot, 0, 0, looped),
        }
    }

    /// Play prepared grid-synced SFX MML on the transport channels.
    pub fn play_mml_synced(
        &mut self,
        voices: &[String],
        start_secs: f64,
        total_secs: f64,
        looped: bool,
    ) {
        match &mut self.backend {
            Backend::Pyxel(player) => {
                player.play_mml_synced(voices, start_secs, total_secs, looped)
            }
            Backend::Silent(audio) => audio.play_mml_synced(voices, start_secs, total_secs, looped),
        }
    }

    /// Play raw text-mode SFX MML on the transport channels.
    pub fn play_mml_raw(&mut self, voices: &[String], total_secs: Option<f64>, looped: bool) {
        match &mut self.backend {
            Backend::Pyxel(player) => player.play_mml_raw(voices, total_secs, looped),
            Backend::Silent(audio) => audio.play_mml_raw(voices, total_secs, looped),
        }
    }

    pub(crate) fn silent() -> Self {
        Self {
            backend: Backend::Silent(SilentAudio::new()),
            library: Library::default(),
        }
    }

    #[cfg(test)]
    pub(crate) fn silent_with_clock(clock: Box<dyn Clock>) -> Self {
        Self {
            backend: Backend::Silent(SilentAudio::with_clock(clock)),
            library: Library::default(),
        }
    }
}

impl Audio for AudioSystem {
    fn state(&self) -> AudioState {
        AudioSystem::state(self)
    }

    fn set_library(&mut self, library: &Library) {
        AudioSystem::set_library(self, library);
    }

    fn preview_note(&mut self, note: u8, tone: ToneId) {
        if let Backend::Pyxel(player) = &mut self.backend {
            player.preview_note(note, tone, &self.library);
        }
    }

    fn preview_instrument(&mut self, note: u8, instrument: InstrumentId, tone: ToneId) {
        if let Backend::Pyxel(player) = &mut self.backend {
            player.preview_instrument(note, instrument, tone, &self.library);
        }
    }

    fn play(
        &mut self,
        compiled: &CompiledSong,
        start_slot: usize,
        end_slot: usize,
        slice_start_tick: usize,
        seek_tick: usize,
        looped: bool,
    ) {
        match &mut self.backend {
            Backend::Pyxel(player) => player.play(
                compiled,
                start_slot,
                end_slot,
                slice_start_tick,
                seek_tick,
                looped,
            ),
            Backend::Silent(audio) => audio.play(
                compiled,
                start_slot,
                end_slot,
                slice_start_tick,
                seek_tick,
                looped,
            ),
        }
    }

    fn set_looped(&mut self, looped: bool) {
        match &mut self.backend {
            Backend::Pyxel(player) => player.set_looped(looped),
            Backend::Silent(audio) => audio.set_looped(looped),
        }
    }

    fn play_mml_synced(
        &mut self,
        voices: &[String],
        start_secs: f64,
        total_secs: f64,
        looped: bool,
    ) {
        AudioSystem::play_mml_synced(self, voices, start_secs, total_secs, looped);
    }

    fn play_mml_raw(&mut self, voices: &[String], total_secs: Option<f64>, looped: bool) {
        AudioSystem::play_mml_raw(self, voices, total_secs, looped);
    }

    fn mml_active(&self) -> bool {
        match &self.backend {
            Backend::Pyxel(player) => player.mml_active(),
            Backend::Silent(audio) => audio.mml_active(),
        }
    }

    fn mml_elapsed(&self) -> Option<f64> {
        match &self.backend {
            Backend::Pyxel(player) => player.mml_elapsed(),
            Backend::Silent(audio) => audio.mml_elapsed(),
        }
    }

    fn audition_sfx_note(&mut self, pitch: u8, tone: u32) {
        if let Backend::Pyxel(player) = &mut self.backend {
            player.audition_sfx_note(pitch, tone);
        }
    }

    fn stop(&mut self) {
        match &mut self.backend {
            Backend::Pyxel(player) => player.stop(),
            Backend::Silent(audio) => audio.stop(),
        }
    }

    fn stop_preview(&mut self) {
        match &mut self.backend {
            Backend::Pyxel(player) => player.stop_preview(),
            Backend::Silent(audio) => audio.stop_preview(),
        }
    }

    fn position(&self) -> Option<StepPosition> {
        match &self.backend {
            Backend::Pyxel(player) => player.position(),
            Backend::Silent(audio) => audio.position(),
        }
    }
}

/// The subset of `library` audition can resolve: tones and instruments in source order.
fn audition_library(library: &Library) -> Library {
    Library {
        tones: library.tones.clone(),
        instruments: library.instruments.clone(),
        ..Library::default()
    }
}

/// Run one initialization attempt; `true` only when it returned `Ok`.
fn guard_init<F>(attempt: F) -> bool
where
    F: FnOnce() -> Result<(), String> + UnwindSafe,
{
    std::panic::catch_unwind(attempt).is_ok_and(|result| result.is_ok())
}

/// Select the backend for an attempt: success is the pyxel sink, error/panic is silent.
fn start<F>(attempt: F) -> AudioSystem
where
    F: FnOnce() -> Result<(), String> + UnwindSafe,
{
    if guard_init(attempt) {
        AudioSystem {
            backend: Backend::Pyxel(Player::new(PyxelSink::new())),
            library: Library::default(),
        }
    } else {
        AudioSystem::silent()
    }
}

#[cfg(test)]
mod test_support;

#[cfg(test)]
mod tests;
