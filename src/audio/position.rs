//! Playhead maths: absolute tick to slot/step, and the span a play request covers.
//!
//! The mapping comes from the compiled per-step tick offsets, never from
//! `speed * bar`, so a step's `speed` override moves the playhead with it.

use crate::audio::StepPosition;
use crate::tracker::CompiledSong;

/// Compiled ticks per second; the compiler always emits speed 1.
pub(super) const TICKS_PER_SECOND: f64 = 120.0;

/// What one play request plays and where the playhead sits in it.
#[derive(Debug, Clone)]
pub(super) struct Playhead {
    step_offsets: Vec<usize>,
    slot_offsets: Vec<usize>,
    /// Absolute tick where the played slice begins (range start plus `slice_start_tick`).
    base_tick: usize,
    /// Slice length in ticks; the compiled sound has exactly this many ticks.
    length_ticks: usize,
    looped: bool,
    /// Elapsed tick where the current one-shot pass began. Zero for a slice that
    /// never looped; turning loop off mid-pass sets it to the current pass's
    /// start so the pass finishes instead of ending at the absolute slice end.
    pass_start_ticks: usize,
}

impl Playhead {
    /// Build the playhead for `start_slot..=end_slot`, beginning `slice_start_tick` ticks
    /// into the range. This mirrors `CompiledSong::slice`'s span without copying audio.
    pub(super) fn new(
        compiled: &CompiledSong,
        start_slot: usize,
        end_slot: usize,
        slice_start_tick: usize,
        looped: bool,
    ) -> Self {
        let base_tick = compiled
            .slot_tick_offsets
            .get(start_slot)
            .copied()
            .unwrap_or(0)
            .saturating_add(slice_start_tick);
        let end_tick = compiled
            .slot_tick_offsets
            .get(end_slot.saturating_add(1))
            .copied()
            .unwrap_or(base_tick);
        Self {
            step_offsets: compiled.step_tick_offsets.clone(),
            slot_offsets: compiled.slot_tick_offsets.clone(),
            base_tick,
            length_ticks: end_tick.saturating_sub(base_tick),
            looped,
            pass_start_ticks: 0,
        }
    }

    /// Whether the slice currently repeats at its end.
    pub(super) fn looped(&self) -> bool {
        self.looped
    }

    /// Change looping mid-pass, as of `elapsed_secs` (the same elapsed value
    /// [`Self::locate`] consumes). Turning loop off lets the current pass play
    /// out and then ends; turning it back on before that end loops again.
    /// Turning loop on after a one-shot slice already finished is ignored, so
    /// a finished transport is never resurrected.
    pub(super) fn set_looped(&mut self, looped: bool, elapsed_secs: f64) {
        if self.looped == looped || self.length_ticks == 0 {
            return;
        }
        let ticks = elapsed_ticks(elapsed_secs);
        if looped {
            if ticks.saturating_sub(self.pass_start_ticks) >= self.length_ticks {
                return;
            }
        } else {
            self.pass_start_ticks = (ticks / self.length_ticks) * self.length_ticks;
        }
        self.looped = looped;
    }

    /// The slot and step shown after `elapsed_secs` of this play request, if still playing.
    ///
    /// A looped slice wraps back to its own start; a one-shot slice ends at its last
    /// tick. The elapsed value already includes any seek passed to the backend.
    pub(super) fn locate(&self, elapsed_secs: f64) -> Option<StepPosition> {
        if self.length_ticks == 0 {
            return None;
        }
        let ticks = elapsed_ticks(elapsed_secs);
        let ticks = if self.looped {
            ticks % self.length_ticks
        } else {
            let ticks = ticks.saturating_sub(self.pass_start_ticks);
            if ticks >= self.length_ticks {
                return None;
            }
            ticks
        };
        step_position(
            &self.step_offsets,
            &self.slot_offsets,
            self.base_tick + ticks,
        )
    }
}

/// Whole ticks in an elapsed-seconds value, as [`Playhead::locate`] consumes it.
fn elapsed_ticks(elapsed_secs: f64) -> usize {
    (elapsed_secs.max(0.0) * TICKS_PER_SECOND).floor() as usize
}

/// Map an absolute compiled tick to its slot and the step within that slot.
fn step_position(
    step_offsets: &[usize],
    slot_offsets: &[usize],
    tick: usize,
) -> Option<StepPosition> {
    let total_ticks = *slot_offsets.last()?;
    if step_offsets.is_empty() || tick >= total_ticks {
        return None;
    }
    let slot = slot_offsets[..slot_offsets.len().saturating_sub(1)]
        .partition_point(|offset| *offset <= tick)
        .checked_sub(1)?;
    let global_step = step_offsets
        .partition_point(|offset| *offset <= tick)
        .checked_sub(1)?;
    let slot_start_step = step_offsets.partition_point(|offset| *offset < slot_offsets[slot]);
    Some(StepPosition {
        slot,
        step: global_step.saturating_sub(slot_start_step),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracker::compiled::CompiledChannel;

    fn compiled(step_offsets: Vec<usize>, slot_offsets: Vec<usize>) -> CompiledSong {
        CompiledSong {
            channels: std::array::from_fn(|_| CompiledChannel {
                notes: String::new(),
                tone: String::new(),
                volume: String::new(),
                effect: String::new(),
                speed: 1,
            }),
            step_tick_offsets: step_offsets,
            slot_tick_offsets: slot_offsets,
        }
    }

    #[test]
    fn ticks_map_to_their_step_offset_and_never_past_the_next_one() {
        let song = compiled(vec![0, 15, 30, 45], vec![0, 45]);
        assert_eq!(
            step_position(&song.step_tick_offsets, &song.slot_tick_offsets, 0),
            Some(StepPosition { slot: 0, step: 0 })
        );
        assert_eq!(
            step_position(&song.step_tick_offsets, &song.slot_tick_offsets, 14),
            Some(StepPosition { slot: 0, step: 0 })
        );
        assert_eq!(
            step_position(&song.step_tick_offsets, &song.slot_tick_offsets, 15),
            Some(StepPosition { slot: 0, step: 1 })
        );
        assert_eq!(
            step_position(&song.step_tick_offsets, &song.slot_tick_offsets, 44),
            Some(StepPosition { slot: 0, step: 2 })
        );
    }

    #[test]
    fn a_later_slot_reports_its_own_step_index() {
        let song = compiled(vec![0, 15, 30, 45], vec![0, 30, 60]);
        assert_eq!(
            step_position(&song.step_tick_offsets, &song.slot_tick_offsets, 30),
            Some(StepPosition { slot: 1, step: 0 })
        );
        assert_eq!(
            step_position(&song.step_tick_offsets, &song.slot_tick_offsets, 45),
            Some(StepPosition { slot: 1, step: 1 })
        );
    }

    #[test]
    fn the_end_tick_has_no_position() {
        let song = compiled(vec![0, 15], vec![0, 30]);
        assert_eq!(
            step_position(&song.step_tick_offsets, &song.slot_tick_offsets, 30),
            None
        );
    }

    #[test]
    fn playhead_starts_at_the_sliced_tick_and_ends_with_a_one_shot_slice() {
        let song = compiled(vec![0, 15, 30, 45], vec![0, 60]);
        let playhead = Playhead::new(&song, 0, 0, 15, false);
        assert_eq!(
            playhead.locate(0.0),
            Some(StepPosition { slot: 0, step: 1 })
        );
        assert_eq!(
            playhead.locate(0.2),
            Some(StepPosition { slot: 0, step: 2 })
        );
        assert_eq!(playhead.locate(0.375), None);
    }

    fn fixture_song() -> crate::model::song::Song {
        serde_json::from_str(include_str!("../../tests/fixtures/compile_song.json"))
            .expect("fixture song parses")
    }

    #[test]
    fn a_step_speed_override_moves_the_offset_and_the_playhead() {
        use crate::tracker::compile::compile;

        let mut song = fixture_song();
        let base = compile(&song).expect("fixture compiles");
        song.patterns[0].steps[4].speed = Some(120);
        let overridden = compile(&song).expect("overridden fixture compiles");

        // Worked from the port: speed 120 through steps 4..7 (7/8 ticks per row instead
        // of 15) then the fixture's step-8 speed 216 (13/14 ticks) puts step 8 at tick
        // 90 instead of tick 120, so one second in lands three steps later.
        assert_eq!(base.step_tick_offsets[8], 120);
        assert_eq!(overridden.step_tick_offsets[8], 90);

        let base_position = Playhead::new(&base, 0, 1, 0, false).locate(1.0);
        let overridden_position = Playhead::new(&overridden, 0, 1, 0, false).locate(1.0);
        assert_eq!(base_position, Some(StepPosition { slot: 0, step: 8 }));
        assert_eq!(
            overridden_position,
            Some(StepPosition { slot: 0, step: 10 })
        );
    }

    #[test]
    fn turning_loop_off_mid_pass_ends_at_the_next_pass_boundary() {
        let song = compiled(vec![0, 15, 30, 45], vec![0, 60]);
        let mut playhead = Playhead::new(&song, 0, 0, 0, true);
        // 0.625 s is 75 ticks: the second pass, one step in.
        assert_eq!(
            playhead.locate(0.625),
            Some(StepPosition { slot: 0, step: 1 })
        );
        playhead.set_looped(false, 0.625);
        // The current pass plays out instead of ending on the spot.
        assert_eq!(
            playhead.locate(0.75),
            Some(StepPosition { slot: 0, step: 2 })
        );
        assert_eq!(
            playhead.locate(0.99),
            Some(StepPosition { slot: 0, step: 3 })
        );
        assert_eq!(playhead.locate(1.0), None);
    }

    #[test]
    fn turning_loop_back_on_before_the_end_wraps_again() {
        let song = compiled(vec![0, 15, 30, 45], vec![0, 60]);
        let mut playhead = Playhead::new(&song, 0, 0, 0, true);
        playhead.set_looped(false, 0.625);
        playhead.set_looped(true, 0.75);
        assert_eq!(
            playhead.locate(1.0),
            Some(StepPosition { slot: 0, step: 0 })
        );
        assert_eq!(
            playhead.locate(1.125),
            Some(StepPosition { slot: 0, step: 1 })
        );
    }

    #[test]
    fn turning_loop_on_from_a_one_shot_before_its_end_wraps_at_the_end() {
        let song = compiled(vec![0, 15, 30, 45], vec![0, 60]);
        let mut playhead = Playhead::new(&song, 0, 0, 0, false);
        playhead.set_looped(true, 0.25);
        assert_eq!(
            playhead.locate(0.5),
            Some(StepPosition { slot: 0, step: 0 })
        );
        assert_eq!(
            playhead.locate(0.625),
            Some(StepPosition { slot: 0, step: 1 })
        );
    }

    #[test]
    fn turning_loop_on_after_a_finished_one_shot_does_not_resurrect_it() {
        let song = compiled(vec![0, 15, 30, 45], vec![0, 60]);
        let mut playhead = Playhead::new(&song, 0, 0, 0, false);
        assert_eq!(playhead.locate(0.5), None);
        playhead.set_looped(true, 0.5);
        assert_eq!(playhead.locate(0.625), None);
    }

    #[test]
    fn a_looped_playhead_restarts_at_the_slice_start() {
        let song = compiled(vec![0, 15, 30, 45], vec![0, 60]);
        let playhead = Playhead::new(&song, 0, 0, 15, true);
        // The slice spans ticks 15..60, i.e. 45 ticks or 0.375 s.
        assert_eq!(
            playhead.locate(0.375),
            Some(StepPosition { slot: 0, step: 1 })
        );
        assert_eq!(
            playhead.locate(0.5),
            Some(StepPosition { slot: 0, step: 2 })
        );
    }
}
