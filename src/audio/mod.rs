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

use std::any::Any;
use std::panic::UnwindSafe;
use std::sync::OnceLock;

use crate::model::ids::{InstrumentId, ToneId};
use crate::model::library::Library;
use crate::tracker::CompiledSong;

use player::Player;
use pyxel_backend::PyxelSink;
use silent::{Clock, SilentAudio};

/// The four pyxel channels the whole audio module works with.
pub(super) const CHANNELS: usize = 4;

/// Playhead position inside the played slice: the slot being played and the step within
/// that slot (0-based, as the tracker grid numbers rows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepPosition {
    pub slot: usize,
    pub step: usize,
}

/// The single seam every audio caller uses (spec: Playback).
pub trait Audio {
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
    /// The library audition resolves tone and instrument ids from; the shell updates it
    /// whenever the open song's library changes.
    library: Library,
}

/// Initialize audio once per process; always returns a usable handle.
pub fn init() -> AudioSystem {
    AudioSystem::init()
}

impl AudioSystem {
    /// Initialize pyxel once per process and fall back to silence on error or panic.
    pub fn init() -> Self {
        static ATTEMPTED: OnceLock<()> = OnceLock::new();
        if ATTEMPTED.set(()).is_err() {
            // pyxel asserts on a second initialization, so a repeated call stays silent.
            return Self::silent();
        }
        start(|| pyxel::init(1, 1, None, None, None, None, None, None, Some(true)))
    }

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

    /// Whether a working backend is attached.
    pub fn available(&self) -> bool {
        self.state() == AudioState::Ready
    }

    /// Replace the library audition resolves ids from.
    pub fn set_library(&mut self, library: &Library) {
        self.library = library.clone();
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

    pub(crate) fn silent() -> Self {
        Self {
            backend: Backend::Silent(SilentAudio::new()),
            library: Library::default(),
        }
    }

    pub(crate) fn silent_with_clock(clock: Box<dyn Clock>) -> Self {
        Self {
            backend: Backend::Silent(SilentAudio::with_clock(clock)),
            library: Library::default(),
        }
    }
}

impl Audio for AudioSystem {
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

/// Run one initialization attempt, catching a panic and turning it into an error.
fn guard_init<F>(attempt: F) -> Result<(), String>
where
    F: FnOnce() -> Result<(), String> + UnwindSafe,
{
    match std::panic::catch_unwind(attempt) {
        Ok(result) => result,
        Err(payload) => Err(panic_message(payload.as_ref())),
    }
}

fn panic_message(payload: &(dyn Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<String>() {
        return message.clone();
    }
    if let Some(message) = payload.downcast_ref::<&str>() {
        return (*message).to_string();
    }
    "audio initialization panicked".to_string()
}

/// Select the backend for an attempt: success is the pyxel sink, error/panic is silent.
fn start<F>(attempt: F) -> AudioSystem
where
    F: FnOnce() -> Result<(), String> + UnwindSafe,
{
    match guard_init(attempt) {
        Ok(()) => AudioSystem {
            backend: Backend::Pyxel(Player::new(PyxelSink::new())),
            library: Library::default(),
        },
        Err(_) => AudioSystem::silent(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::tracker::compiled::CompiledChannel;

    #[derive(Clone, Default)]
    struct FakeClock(Arc<Mutex<f64>>);

    impl FakeClock {
        fn advance(&self, seconds: f64) {
            let mut now = self.0.lock().unwrap();
            *now += seconds;
        }
    }

    impl Clock for FakeClock {
        fn seconds(&self) -> f64 {
            *self.0.lock().unwrap()
        }
    }

    fn compiled() -> CompiledSong {
        CompiledSong {
            channels: std::array::from_fn(|_| CompiledChannel {
                notes: String::new(),
                tone: String::new(),
                volume: String::new(),
                effect: String::new(),
                speed: 1,
            }),
            step_tick_offsets: vec![0, 15, 30, 45],
            slot_tick_offsets: vec![0, 60],
        }
    }

    #[test]
    fn an_init_error_selects_the_silent_backend() {
        let audio = start(|| Err("no audio device".to_string()));
        assert_eq!(audio.state(), AudioState::Unavailable);
    }

    #[test]
    fn an_init_panic_is_caught_and_selects_the_silent_backend() {
        let audio = start(|| panic!("no audio device"));
        assert_eq!(audio.state(), AudioState::Unavailable);
    }

    #[test]
    fn guard_init_reports_the_error_or_panic_message() {
        assert_eq!(
            guard_init(|| Err("no device".to_string())),
            Err("no device".to_string())
        );
        let message = guard_init(|| panic!("boom")).expect_err("panic is an error");
        assert_eq!(message, "boom");
    }

    #[test]
    fn silent_playback_moves_the_playhead_but_makes_no_request() {
        let clock = FakeClock::default();
        let mut audio = AudioSystem::silent_with_clock(Box::new(clock.clone()));
        audio.play_slots(&compiled(), 0, 0, false);
        clock.advance(0.25);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 2 }));
        // Audition and stop are silent no-ops; the playhead keeps its own progress.
        audio.preview_note(36, 0);
        audio.preview_instrument(36, 0, 0);
        audio.stop_preview();
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 2 }));
        audio.stop();
        assert_eq!(audio.position(), None);
    }

    #[test]
    fn pyxel_initializes_at_most_once_and_never_blocks_startup() {
        let first = AudioSystem::init();
        assert!(matches!(
            first.state(),
            AudioState::Ready | AudioState::Unavailable
        ));
        // A second call must not initialize pyxel again; pyxel asserts on that.
        let second = AudioSystem::init();
        assert_eq!(second.state(), AudioState::Unavailable);
    }
}
