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
        }
    }

    /// The slot and step shown after `elapsed_secs` of this play request, if still playing.
    ///
    /// A looped slice wraps back to its own start; a one-shot slice ends at its last
    /// tick. The elapsed value already includes any seek passed to the backend.
    pub(super) fn locate(&self, elapsed_secs: f64) -> Option<StepPosition> {
        if self.length_ticks == 0 {
            return None;
        }
        let ticks = (elapsed_secs.max(0.0) * TICKS_PER_SECOND).floor() as usize;
        let ticks = if self.looped {
            ticks % self.length_ticks
        } else {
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
