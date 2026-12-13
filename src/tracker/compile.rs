//! Faithful port of `sounds.py` `compile`/`putNotes` over the model song.
//!
//! One cumulative channel state is carried across the flattened slot timeline. The one
//! deliberate divergence from the Python source is the layout-change reset: when a
//! pattern's effective layout differs from the previous pattern's, all four channel
//! states return to (tone 0, volume 7, gate 16, rest) before its step 0 controls apply.

use thiserror::Error;

use crate::model::ids::{PatternId, ToneId};
use crate::model::layout::Layout;
use crate::model::note::LaneNote;
use crate::model::song::{PATTERN_STEPS, Song};
use crate::model::step::{Lane, Step};

use super::compiled::{CHANNELS, CompiledSong};
use super::voice::{ChannelBuilder, ChannelState, put_notes};

/// Why a song cannot be compiled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CompileError {
    /// The library has no tones at all, so channel state cannot resolve one.
    #[error("the song library has no tones")]
    NoTone,
    /// A lane or the initial state references a tone id that is not in the library.
    #[error("tone id {0} is not in the song library")]
    MissingTone(ToneId),
    /// A drum cell references a key no instrument claims.
    #[error("drum key {0} has no instrument in the song library")]
    MissingInstrument(u8),
    /// A drum cell's instrument has an empty pitch sweep.
    #[error("the instrument for drum key {0} has no notes")]
    EmptyInstrument(u8),
    /// The arrangement references a pattern id that is not in the pool.
    #[error("arrangement references missing pattern {0}")]
    MissingPattern(PatternId),
}
/// Compile the song's arrangement into four pyxel channels.
pub fn compile(song: &Song) -> Result<CompiledSong, CompileError> {
    if song.libraries.tones.is_empty() {
        return Err(CompileError::NoTone);
    }

    let slots = build_slots(song)?;
    let has_event: Vec<[bool; CHANNELS]> = slots
        .iter()
        .flat_map(|slot| slot.rows.iter())
        .map(|row| std::array::from_fn(|channel| row.channels[channel].note.is_some()))
        .collect();
    let total_rows = has_event.len();
    let default_tone = song.libraries.tones.first().map_or(0, |tone| tone.id);

    let mut states: [ChannelState<'_>; CHANNELS] =
        std::array::from_fn(|_| ChannelState::new(default_tone));
    let mut results: [ChannelBuilder; CHANNELS] = std::array::from_fn(|_| ChannelBuilder::new());
    let mut step_ticks: Vec<usize> = Vec::with_capacity(total_rows);
    let mut slot_ticks: Vec<usize> = Vec::with_capacity(slots.len() + 1);
    let mut emitted_ticks = 0usize;

    let mut speed = song.generator.speed;
    let mut step_den = song.generator.step;
    let mut note_len = f64::from(speed) * (48.0 / f64::from(step_den));
    let mut carry = 0.0f64;
    let mut previous_layout: Option<Layout> = None;
    let mut row_index = 0usize;

    for slot in &slots {
        if previous_layout.is_some_and(|previous| previous != slot.layout) {
            for state in &mut states {
                state.reset(default_tone);
            }
        }
        previous_layout = Some(slot.layout);
        slot_ticks.push(emitted_ticks);

        for row in &slot.rows {
            if let Some(new_speed) = row.speed {
                note_len = note_len / f64::from(speed) * f64::from(new_speed);
                speed = new_speed;
            }
            if let Some(new_step) = row.step {
                step_den = new_step;
                note_len = f64::from(speed) * (48.0 / f64::from(new_step));
            }
            debug_assert!(step_den != 0);

            step_ticks.push(emitted_ticks);
            let ticks = ((carry + note_len) / 48.0).floor() - (carry / 48.0).floor();
            emitted_ticks += ticks.max(0.0) as usize;
            carry += note_len;

            for channel in 0..CHANNELS {
                let state = &mut states[channel];
                let input = &row.channels[channel];
                if let Some(tone) = input.tone {
                    state.tone = tone;
                }
                if let Some(volume) = input.volume {
                    state.volume = volume;
                }
                if let Some(gate) = input.gate {
                    state.quantize = f64::from(gate) / 16.0;
                }
                let note_count = if input.note.is_some() {
                    note_count(&has_event, row_index, channel)
                } else {
                    state.note_cnt
                };
                state.apply_note(input.note, note_count, &song.libraries)?;
                put_notes(note_len, state, &song.libraries, &mut results[channel])?;
                state.tick += note_len;
            }
            row_index += 1;
        }
    }
    slot_ticks.push(emitted_ticks);

    Ok(CompiledSong {
        channels: results.map(ChannelBuilder::finish),
        step_tick_offsets: step_ticks,
        slot_tick_offsets: slot_ticks,
    })
}

fn note_count(has_event: &[[bool; CHANNELS]], row_index: usize, channel: usize) -> usize {
    let mut count = 1;
    while row_index + count < has_event.len() {
        if has_event[row_index + count][channel] {
            break;
        }
        count += 1;
    }
    count
}

#[derive(Clone, Copy)]
struct ChannelInput {
    tone: Option<ToneId>,
    volume: Option<u8>,
    gate: Option<u8>,
    note: Option<LaneNote>,
}

struct Row {
    speed: Option<u16>,
    step: Option<u8>,
    channels: [ChannelInput; CHANNELS],
}

struct SlotRows {
    layout: Layout,
    rows: Vec<Row>,
}

fn build_slots(song: &Song) -> Result<Vec<SlotRows>, CompileError> {
    let mut slots = Vec::with_capacity(song.arrangement.len());
    for pattern_id in &song.arrangement {
        let pattern = song
            .pattern(*pattern_id)
            .ok_or(CompileError::MissingPattern(*pattern_id))?;
        let layout = pattern.layout.unwrap_or(song.generator.layout);
        let mut rows = Vec::with_capacity(PATTERN_STEPS);
        for index in 0..PATTERN_STEPS {
            let step = pattern
                .steps
                .get(index)
                .copied()
                .unwrap_or_else(Step::empty);
            rows.push(build_row(&step, layout));
        }
        slots.push(SlotRows { layout, rows });
    }
    Ok(slots)
}

fn build_row(step: &Step, layout: Layout) -> Row {
    let mut channels = [ChannelInput {
        tone: None,
        volume: None,
        gate: None,
        note: Some(LaneNote::Rest),
    }; CHANNELS];
    for lane in Lane::ALL {
        let Some(channel) = layout.channel(lane) else {
            continue;
        };
        let lane_step = step.lane(lane);
        channels[channel] = ChannelInput {
            tone: lane_step.tone,
            volume: lane_step.volume,
            gate: lane_step.gate,
            note: match lane_step.note {
                LaneNote::Hold => None,
                other => Some(other),
            },
        };
    }
    Row {
        speed: step.speed,
        step: step.step,
        channels,
    }
}

#[cfg(test)]
mod tests {
    use super::super::range::note_tokens;
    use super::super::voice::shorten;
    use super::*;
    use crate::model::note::DrumKey;
    use crate::model::step::LaneStep;
    use crate::model::tone::Wave;

    const SONG: &str = include_str!("../../tests/fixtures/compile_song.json");
    const EXPECTED: &str = include_str!("../../tests/fixtures/compile_expected.json");

    fn song() -> Song {
        serde_json::from_str(SONG).expect("fixture song parses")
    }

    #[test]
    fn compiled_output_matches_the_python_sources_bytes() {
        let compiled = compile(&song()).expect("fixture compiles");
        let expected: serde_json::Value = serde_json::from_str(EXPECTED).unwrap();
        assert_eq!(serde_json::to_value(&compiled).unwrap(), expected);
    }

    #[test]
    fn fixture_accumulates_timing_and_lane_state_across_the_slot_boundary() {
        let compiled = compile(&song()).unwrap();

        // 8 steps at speed 240 / 1/16 = 15 ticks each; speed 216 yields 13/14 ticks.
        assert_eq!(compiled.step_tick_offsets[0], 0);
        assert_eq!(compiled.step_tick_offsets[8], 120);
        assert_eq!(compiled.slot_tick_offsets, vec![0, 228, 444]);
        assert_eq!(compiled.step_tick_offsets[16], 228);
        assert_eq!(compiled.total_ticks(), 444);

        // Slot 1 step 0 omits lane controls, so slot 0's tone 0 / volume 6 persist.
        let slot_one = compiled.slice(1, 1, 0);
        assert_eq!(slot_one[0].tone, "T".repeat(216));
        assert_eq!(slot_one[0].volume.chars().next(), Some('6'));
    }

    #[test]
    fn all_rest_lane_is_a_per_tick_r_run_and_notes_are_never_shortened() {
        let compiled = compile(&song()).unwrap();
        for channel in [2, 3] {
            let notes = &compiled.channels[channel].notes;
            assert_eq!(notes.len(), compiled.total_ticks());
            assert!(notes.chars().all(|note| note == 'r'));
        }
        // The shortened fields still collapse to one character.
        assert_eq!(compiled.channels[2].tone, "T");
        assert_eq!(compiled.channels[2].volume, "0");
    }

    #[test]
    fn zero_tone_library_yields_typed_no_tone() {
        let mut song = song();
        song.libraries.tones.clear();
        assert_eq!(compile(&song), Err(CompileError::NoTone));
    }

    #[test]
    fn missing_tone_id_is_reported_rather_than_panicking() {
        let mut song = song();
        song.patterns[0].steps[0].melody.tone = Some(ToneId::MAX);
        assert_eq!(compile(&song), Err(CompileError::MissingTone(ToneId::MAX)));
    }

    #[test]
    fn range_slice_matches_the_source_range_sound_for_a_shortened_tone() {
        let compiled = compile(&song()).unwrap();
        let channel = &compiled.channels[0];
        // Slot 0 spans ticks 0..228; starting at tick 10 leaves 218 ticks.
        let sliced = compiled.slice(0, 0, 10);

        assert_eq!(sliced[0].tone, "T".repeat(218));
        assert_eq!(sliced[0].effect, "n".repeat(218));
        let volume: String = channel.volume.chars().skip(10).take(218).collect();
        assert_eq!(sliced[0].volume, volume);

        // Notes follow token count, preserving multi-character tokens.
        assert_eq!(note_tokens(&sliced[0].notes).count(), 218);
        let expected_notes: String = note_tokens(&channel.notes).skip(10).take(218).collect();
        assert_eq!(sliced[0].notes, expected_notes);
        assert!(sliced[0].notes.chars().count() > 218);
    }

    #[test]
    fn slicing_the_final_tick_keeps_one_tick_per_field() {
        let compiled = compile(&song()).unwrap();
        let sliced = compiled.slice(0, 0, 227);
        assert_eq!(sliced[0].tone, "T");
        assert_eq!(sliced[0].effect, "n");
        assert_eq!(sliced[0].volume.len(), 1);
        assert_eq!(note_tokens(&sliced[0].notes).count(), 1);
    }

    fn tone7_as_square(song: &mut Song) {
        song.libraries.tones[1].wave = Wave::Square;
    }

    #[test]
    fn layout_change_resets_channel_state_before_the_new_patterns_step_zero() {
        let mut song = song();
        tone7_as_square(&mut song);
        song.patterns[0].layout = Some(Layout::DRUMS);
        song.patterns[0].steps[0].drums = LaneStep {
            note: LaneNote::DrumKey(DrumKey::new(1).unwrap()),
            tone: Some(7),
            volume: Some(3),
            gate: Some(14),
        };
        song.patterns[1].layout = Some(Layout::SUB);
        song.patterns[1].steps[0].sub = LaneStep::pitch(36);

        let compiled = compile(&song).unwrap();
        let slot_two = compiled.slice(1, 1, 0);
        // A reset returns channel 2 to tone id 0 (triangle) and volume 7, so the sub
        // note cannot inherit the drum lane's square tone or volume 3.
        assert_eq!(slot_two[2].tone, "T".repeat(216));
        assert_eq!(slot_two[2].volume.chars().next(), Some('7'));
    }

    #[test]
    fn drum_cells_resolve_the_instrument_by_key_and_walk_its_sweep() {
        let mut song = song();
        song.patterns[0].layout = Some(Layout::DRUMS);
        song.patterns[0].steps[0].drums = LaneStep {
            note: LaneNote::DrumKey(DrumKey::new(1).unwrap()),
            tone: Some(0),
            volume: None,
            gate: None,
        };
        song.arrangement.truncate(1);

        let compiled = compile(&song).unwrap();
        let drums = &compiled.channels[2];
        assert!(drums.notes.starts_with("c3c2"));
        assert_eq!(drums.tone.chars().next(), Some('N'));
    }

    #[test]
    fn an_unchanged_layout_never_resets_at_the_slot_boundary() {
        let mut song = song();
        tone7_as_square(&mut song);
        song.patterns[0].steps[0].melody = LaneStep {
            note: LaneNote::Pitch(36),
            tone: Some(7),
            volume: Some(2),
            gate: Some(14),
        };

        let compiled = compile(&song).unwrap();
        let slot_two = compiled.slice(1, 1, 0);
        assert_eq!(slot_two[0].tone, "S".repeat(216));
        assert_eq!(slot_two[0].volume.chars().next(), Some('2'));
    }

    #[test]
    fn layout_reset_keeps_the_tick_phase_so_rows_stay_aligned() {
        let mut song = song();
        song.patterns[0].steps[0].speed = Some(360);
        song.patterns[0].steps[1].speed = Some(240);
        song.patterns[0].steps[8].speed = None;
        song.patterns[1].layout = Some(Layout::SUB);
        song.patterns[1].steps[0].speed = Some(216);
        song.patterns[1].steps[7].speed = Some(240);
        song.patterns[1].steps[0].sub = LaneStep::pitch(36);

        let compiled = compile(&song).unwrap();
        // Slot 0 ends mid-tick (247.5); slot 1 begins with that phase, so a reset must
        // not restart its local tick at zero or its fields come up one tick short.
        assert_eq!(compiled.total_ticks(), 477);
        for channel in 0..CHANNELS {
            assert_eq!(
                note_tokens(&compiled.channels[channel].notes).count(),
                compiled.total_ticks(),
                "channel {channel}"
            );
        }
    }

    #[test]
    fn initial_channel_state_uses_the_first_tone_not_tone_id_zero() {
        let mut song = song();
        song.libraries.tones.remove(0);
        song.libraries.tones[0].wave = Wave::Square;
        for pattern in &mut song.patterns {
            for step in &mut pattern.steps {
                for lane in Lane::ALL {
                    step.lane_mut(lane).tone = None;
                }
            }
        }

        let compiled = compile(&song).unwrap();
        assert_eq!(compiled.channels[0].tone, "S");
        assert_eq!(compiled.channels[2].tone, "S");
    }

    #[test]
    fn empty_arrangement_serializes_null_channels_like_the_source() {
        let mut song = song();
        song.arrangement.clear();
        let value = serde_json::to_value(compile(&song).unwrap()).unwrap();
        assert_eq!(value, serde_json::json!([null, null, null, null]));
    }

    #[test]
    fn shorten_collapses_only_all_identical_fields() {
        assert_eq!(shorten("TTTT"), "T");
        assert_eq!(shorten("TTNT"), "TTNT");
        assert_eq!(shorten(""), "");
    }
}
