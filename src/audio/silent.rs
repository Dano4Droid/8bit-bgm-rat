//! The silent fallback used when pyxel cannot initialize or a runtime error disables it.
//!
//! Playback and audition are no-ops, but a wall clock still advances the playhead so the
//! UI keeps drawing a moving position while the status line says `audio unavailable`.

use std::time::Instant;

use crate::model::ids::{InstrumentId, ToneId};
use crate::tracker::CompiledSong;

use super::Audio;
use super::StepPosition;
use super::position::Playhead;

/// A monotonic seconds source; tests inject a controllable one.
pub(crate) trait Clock {
    fn seconds(&self) -> f64;
}

/// The real clock, measuring from construction.
pub(super) struct SystemClock {
    start: Instant,
}

impl SystemClock {
    pub(super) fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Clock for SystemClock {
    fn seconds(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }
}

/// Silent audio: no pyxel, no channels, a clock-driven playhead.
pub(super) struct SilentAudio {
    clock: Box<dyn Clock>,
    started: f64,
    playhead: Option<Playhead>,
}

impl SilentAudio {
    pub(super) fn new() -> Self {
        Self::with_clock(Box::new(SystemClock::new()))
    }

    pub(super) fn with_clock(clock: Box<dyn Clock>) -> Self {
        Self {
            clock,
            started: 0.0,
            playhead: None,
        }
    }
}

impl Audio for SilentAudio {
    fn preview_note(&mut self, _note: u8, _tone: ToneId) {}

    fn preview_instrument(&mut self, _note: u8, _instrument: InstrumentId, _tone: ToneId) {}

    fn play(
        &mut self,
        compiled: &CompiledSong,
        start_slot: usize,
        end_slot: usize,
        slice_start_tick: usize,
        _seek_tick: usize,
        looped: bool,
    ) {
        self.started = self.clock.seconds();
        self.playhead = Some(Playhead::new(
            compiled,
            start_slot,
            end_slot,
            slice_start_tick,
            looped,
        ));
    }

    fn stop(&mut self) {
        self.playhead = None;
    }

    fn stop_preview(&mut self) {}

    fn position(&self) -> Option<StepPosition> {
        let playhead = self.playhead.as_ref()?;
        let elapsed = (self.clock.seconds() - self.started).max(0.0);
        playhead.locate(elapsed)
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
            // Four steps of 15 ticks in one 60-tick slot.
            step_tick_offsets: vec![0, 15, 30, 45],
            slot_tick_offsets: vec![0, 60],
        }
    }

    fn silent() -> (SilentAudio, FakeClock) {
        let clock = FakeClock::default();
        let audio = SilentAudio::with_clock(Box::new(clock.clone()));
        (audio, clock)
    }

    #[test]
    fn the_playhead_advances_while_silent() {
        let (mut audio, clock) = silent();
        audio.play(&compiled(), 0, 0, 0, 0, false);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 0 }));

        clock.advance(0.25);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 2 }));

        clock.advance(0.125);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 3 }));
    }

    #[test]
    fn a_one_shot_slice_stops_reporting_at_its_end_and_stop_clears_it() {
        let (mut audio, clock) = silent();
        audio.play(&compiled(), 0, 0, 0, 0, false);
        clock.advance(0.25);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 2 }));
        clock.advance(0.25);
        assert_eq!(audio.position(), None);
        audio.stop();
        assert_eq!(audio.position(), None);
    }

    #[test]
    fn a_looped_slice_restarts_at_its_own_start() {
        let (mut audio, clock) = silent();
        audio.play(&compiled(), 0, 0, 0, 0, true);
        clock.advance(0.5);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 0 }));
        clock.advance(0.125);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 1 }));
    }

    #[test]
    fn audition_is_silent_and_never_blocks_position() {
        let (mut audio, clock) = silent();
        audio.preview_note(36, 0);
        audio.preview_instrument(36, 0, 0);
        audio.stop_preview();
        audio.play(&compiled(), 0, 0, 0, 0, false);
        clock.advance(0.125);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 1 }));
    }
}
