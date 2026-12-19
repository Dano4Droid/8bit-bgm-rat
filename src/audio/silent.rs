//! The silent fallback used when pyxel cannot initialize or a runtime error disables it.
//!
//! Playback and audition are no-ops, but a wall clock still advances the playhead so the
//! UI keeps drawing a moving position while the status line says `audio unavailable`.

use std::time::Instant;

use crate::model::ids::{InstrumentId, ToneId};
use crate::tracker::CompiledSong;

use super::position::Playhead;
use super::{Audio, MmlMode, StepPosition};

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

/// One silent MML transport, advanced by the same wall clock.
struct SilentMml {
    mode: MmlMode,
    start_secs: f64,
    started: f64,
    total_secs: Option<f64>,
    looped: bool,
    voices: usize,
}

impl SilentMml {
    /// Elapsed seconds while active, `None` once a finite one-shot has ended.
    fn elapsed(&self, now: f64) -> Option<f64> {
        if self.voices == 0 {
            return None;
        }
        let dt = (now - self.started).max(0.0);
        match self.total_secs {
            Some(total) if total > 0.0 => {
                if self.looped {
                    Some((self.start_secs + dt) % total)
                } else {
                    let elapsed = self.start_secs + dt;
                    (elapsed < total).then_some(elapsed)
                }
            }
            Some(_) => self.looped.then_some(0.0),
            None => Some(self.start_secs + dt),
        }
    }
}

/// Silent audio: no pyxel, no channels, a clock-driven playhead.
pub(super) struct SilentAudio {
    clock: Box<dyn Clock>,
    started: f64,
    /// `seek_tick` expressed in seconds; the backend reports elapsed time including it,
    /// so the silent playhead must start where a real seek would.
    seek_secs: f64,
    playhead: Option<Playhead>,
    mml: Option<SilentMml>,
}

impl SilentAudio {
    pub(super) fn new() -> Self {
        Self::with_clock(Box::new(SystemClock::new()))
    }

    pub(super) fn with_clock(clock: Box<dyn Clock>) -> Self {
        Self {
            clock,
            started: 0.0,
            seek_secs: 0.0,
            playhead: None,
            mml: None,
        }
    }

    /// Elapsed playback time including the start seek, as the playhead consumes it.
    fn elapsed_secs(&self) -> f64 {
        self.seek_secs + (self.clock.seconds() - self.started).max(0.0)
    }

    fn start_mml(
        &mut self,
        mode: MmlMode,
        voices: usize,
        start_secs: f64,
        total: Option<f64>,
        looped: bool,
    ) {
        self.playhead = None;
        self.mml = (voices > 0).then(|| SilentMml {
            mode,
            start_secs,
            started: self.clock.seconds(),
            total_secs: total,
            looped,
            voices,
        });
    }

    fn mml_now(&self) -> Option<f64> {
        let mml = self.mml.as_ref()?;
        mml.elapsed(self.clock.seconds())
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
        seek_tick: usize,
        looped: bool,
    ) {
        self.mml = None;
        self.started = self.clock.seconds();
        self.seek_secs = seek_tick as f64 / super::position::TICKS_PER_SECOND;
        self.playhead = Some(Playhead::new(
            compiled,
            start_slot,
            end_slot,
            slice_start_tick,
            looped,
        ));
    }

    fn play_mml_synced(
        &mut self,
        voices: &[String],
        start_secs: f64,
        total_secs: f64,
        looped: bool,
    ) {
        self.start_mml(
            MmlMode::Synced,
            voices.len(),
            start_secs,
            Some(total_secs),
            looped,
        );
    }

    fn play_mml_raw(&mut self, voices: &[String], total_secs: Option<f64>, looped: bool) {
        self.start_mml(MmlMode::Raw, voices.len(), 0.0, total_secs, looped);
    }

    fn mml_active(&self) -> bool {
        self.mml_now().is_some()
    }

    fn mml_elapsed(&self) -> Option<f64> {
        self.mml_now()
    }

    fn set_looped(&mut self, looped: bool) {
        if self.playhead.is_some() {
            let elapsed = self.elapsed_secs();
            if let Some(playhead) = self.playhead.as_mut() {
                playhead.set_looped(looped, elapsed);
            }
            return;
        }
        let now = self.clock.seconds();
        let Some(mml) = self.mml.as_mut() else {
            return;
        };
        if mml.looped == looped {
            return;
        }
        match mml.mode {
            MmlMode::Synced => {
                let Some(current) = mml.elapsed(now) else {
                    // A finished one-shot is never resurrected by turning loop on.
                    return;
                };
                mml.start_secs = current;
                mml.started = now;
                mml.looped = looped;
            }
            MmlMode::Raw => {
                if mml.elapsed(now).is_none() {
                    return;
                }
                mml.start_secs = 0.0;
                mml.started = now;
                mml.looped = looped;
            }
        }
    }

    fn stop(&mut self) {
        self.playhead = None;
        self.mml = None;
    }

    fn stop_preview(&mut self) {}

    fn position(&self) -> Option<StepPosition> {
        let playhead = self.playhead.as_ref()?;
        playhead.locate(self.elapsed_secs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::test_support::{FakeClock, compiled};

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
    fn a_seek_starts_the_silent_playhead_at_the_cursor() {
        let (mut audio, clock) = silent();
        // Seek 30 of 60 ticks (two of four steps); elapsed time includes the seek.
        audio.play(&compiled(), 0, 0, 0, 30, false);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 2 }));
        clock.advance(0.125);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 3 }));
        clock.advance(0.125);
        assert_eq!(audio.position(), None);
    }

    #[test]
    fn turning_loop_off_mid_pass_ends_the_slice_at_the_pass_end() {
        let (mut audio, clock) = silent();
        audio.play(&compiled(), 0, 0, 0, 0, true);
        // Into the second pass (60 ticks per pass), one step in.
        clock.advance(0.625);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 1 }));
        audio.set_looped(false);
        // The current pass plays out to its end instead of stopping on the spot.
        clock.advance(0.25);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 3 }));
        clock.advance(0.125);
        assert_eq!(audio.position(), None);
    }

    #[test]
    fn turning_loop_back_on_before_the_end_keeps_looping() {
        let (mut audio, clock) = silent();
        audio.play(&compiled(), 0, 0, 0, 0, true);
        clock.advance(0.625);
        audio.set_looped(false);
        clock.advance(0.125);
        audio.set_looped(true);
        clock.advance(0.25);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 0 }));
        clock.advance(0.125);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 1 }));
    }

    #[test]
    fn turning_loop_on_from_a_one_shot_before_its_end_keeps_looping() {
        let (mut audio, clock) = silent();
        audio.play(&compiled(), 0, 0, 0, 0, false);
        clock.advance(0.25);
        audio.set_looped(true);
        clock.advance(0.25);
        assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 0 }));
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
