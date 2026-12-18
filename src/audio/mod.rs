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
mod tests {
    use super::test_support::{FakeClock, compiled};
    use super::*;
    use crate::model::instrument::Instrument;
    use crate::model::layout::Layout;
    use crate::model::preset::Preset;
    use crate::model::tone::{Tone, Wave};

    #[test]
    fn set_library_keeps_only_audition_families() {
        let source = Library {
            presets: vec![Preset {
                id: 4,
                name: "Preset".into(),
                speed: 216,
                chord: 0,
                bass: 0,
                bass_quantize: 1,
                drums: 0,
                melo_tone: 3,
                sub_tone: 3,
                melo_lowest_note: 28,
                melo_density: 2,
                melo_use16: true,
                layout: Layout::SUB_DRUMS,
            }],
            tones: vec![Tone {
                id: 3,
                name: "Tone".into(),
                wave: Wave::Triangle,
                attack: 0,
                decay: 0,
                sustain: 100,
                release: 0,
                vibrato: 0,
            }],
            instruments: vec![Instrument {
                id: 5,
                key: 1,
                abbr: "BD".into(),
                name: "Bass Drum".into(),
                wave: Wave::Noise,
                notes: vec![36],
                decay: 8,
                sustain: 0,
                velocity: 100,
            }],
            ..Library::default()
        };
        let mut audio = AudioSystem::silent();
        audio.set_library(&source);
        assert!(audio.library.presets.is_empty());
        assert_eq!(audio.library.tones, source.tones);
        assert_eq!(audio.library.instruments, source.instruments);
        assert_eq!(
            audio.library.tone(3).map(|tone| tone.name.as_str()),
            Some("Tone")
        );
        assert_eq!(
            audio
                .library
                .instrument(5)
                .map(|instrument| instrument.name.as_str()),
            Some("Bass Drum")
        );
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
    fn guard_init_catches_an_error_or_a_panic() {
        assert!(!guard_init(|| Err("no device".to_string())));
        assert!(!guard_init(|| panic!("boom")));
        assert!(guard_init(|| Ok(())));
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
    fn turning_loop_off_through_the_system_handle_ends_at_the_pass_end() {
        let clock = FakeClock::default();
        let mut audio = AudioSystem::silent_with_clock(Box::new(clock.clone()));
        audio.play_slots(&compiled(), 0, 0, true);
        // Into the second pass (60 ticks), one step in.
        clock.advance(0.625);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 1 }));
        audio.set_looped(false);
        // The current pass finishes and the transport ends instead of looping.
        clock.advance(0.375);
        assert_eq!(audio.position(), None);
    }

    #[test]
    #[ignore = "initializes the real pyxel/SDL audio backend; run manually (cargo test -- --ignored)"]
    fn pyxel_initializes_at_most_once_and_never_blocks_startup() {
        let first = init();
        assert!(matches!(
            first.state(),
            AudioState::Ready | AudioState::Unavailable
        ));
        // A second call must not initialize pyxel again; pyxel asserts on that.
        let second = init();
        assert_eq!(second.state(), AudioState::Unavailable);
    }
}
