//! Faithful port of `sounds.py` `compile`/`putNotes` over the model song.
//!
//! Musical channel state (tone, volume, gate/quantize, note and instrument pattern) is
//! carried across the flattened slot timeline, but timing is per-pattern: at each slot
//! boundary the effective speed, step-note denominator and derived note length reset to
//! the song generator defaults, together with the compiler fractional carry and every
//! channel's tick phase, so slot slices stay aligned with the tick total. Within a
//! slot an explicit timing override persists forward until changed. This deliberately
//! diverges from the Python source, which accumulates timing across slots and has no
//! layout-change reset: when a pattern's effective layout differs from the previous
//! pattern's, all four channel states return to (tone 0, volume 7, gate 16, rest)
//! before its step 0 controls apply (preserving the just-reset tick phase).

use thiserror::Error;

use crate::model::ids::{PatternId, ToneId};
use crate::model::layout::Layout;
use crate::model::note::LaneNote;
use crate::model::song::{PATTERN_STEPS, Pattern, Song};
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
    #[cfg(test)]
    record_full_song_compile();
    if song.libraries.tones.is_empty() {
        return Err(CompileError::NoTone);
    }

    let slots = build_slots(song)?;
    compile_slots(song, &slots)
}

#[cfg(test)]
thread_local! {
    static FULL_SONG_COMPILES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn record_full_song_compile() {
    FULL_SONG_COMPILES.with(|count| count.set(count.get() + 1));
}

/// Reset the test-only full-song compile counter.
#[cfg(test)]
pub(crate) fn reset_full_song_compiles() {
    FULL_SONG_COMPILES.with(|count| count.set(0));
}

/// Read the test-only full-song compile counter.
#[cfg(test)]
pub(crate) fn full_song_compiles() -> usize {
    FULL_SONG_COMPILES.with(|count| count.get())
}

/// Compile one pattern as a single-slot song from the song defaults.
///
/// This is the tracker's one-bar playback projection of [`compile`]: the
/// pattern's effective layout and steps are compiled against the song's
/// generator defaults and libraries without cloning the whole song.
pub fn compile_pattern(song: &Song, pattern: &Pattern) -> Result<CompiledSong, CompileError> {
    if song.libraries.tones.is_empty() {
        return Err(CompileError::NoTone);
    }

    let layout = pattern.layout.unwrap_or(song.generator.layout);
    let slot = build_slot(pattern, layout);
    compile_slots(song, std::slice::from_ref(&slot))
}

fn compile_slots(song: &Song, slots: &[SlotRows]) -> Result<CompiledSong, CompileError> {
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

    let mut previous_layout: Option<Layout> = None;
    let mut row_index = 0usize;

    for slot in slots {
        // Per-pattern timing reset: every slot starts from the song defaults,
        // with the fractional carry and each channel's tick phase reset
        // together so emitted token lengths stay aligned with the tick total.
        let mut speed = song.generator.speed;
        let mut step_den = song.generator.step;
        let mut note_len = f64::from(speed) * (48.0 / f64::from(step_den));
        let mut carry = 0.0f64;
        let layout_changed = previous_layout.is_some_and(|previous| previous != slot.layout);
        for state in &mut states {
            state.reset_tick_phase();
            if layout_changed {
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
        slots.push(build_slot(pattern, layout));
    }
    Ok(slots)
}

fn build_slot(pattern: &Pattern, layout: Layout) -> SlotRows {
    let mut rows = Vec::with_capacity(PATTERN_STEPS);
    for index in 0..PATTERN_STEPS {
        let step = pattern
            .steps
            .get(index)
            .copied()
            .unwrap_or_else(Step::empty);
        rows.push(build_row(&step, layout));
    }
    SlotRows { layout, rows }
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
mod tests;
