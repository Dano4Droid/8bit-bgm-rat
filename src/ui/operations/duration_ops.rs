//! The song-duration read (R1): song-default tempo figures plus the
//! compiled length of the configured play range, measured from the
//! compiler's own slot tick offsets so per-step timing overrides count
//! exactly as they play. Hand-walking overrides here would duplicate
//! the compiler's note-length and fractional-carry rules and drift
//! from playback, so the estimate never re-derives timing.

use crate::audio::TICKS_PER_SECOND;
use crate::tracker::compile;

use super::super::app::App;
use super::super::tracker::bpm;
use super::outputs::OperationOutput;
use super::support::{open_song, validation_failed};
use super::types::OperationError;

/// Read the open song's duration over its play range. Side-effect free:
/// no snapshot, no dirty marking, no summary.
///
/// Guards, in order: no open song answers `not_found`; an empty
/// arrangement answers `validation_failed` (never a 0.0 measurement);
/// an inconsistent play range answers `validation_failed` before any
/// offset indexing; a song that does not compile answers
/// `validation_failed` naming the compile failure, with no estimate.
pub(crate) fn get_song_duration(app: &App) -> Result<OperationOutput, OperationError> {
    let song = open_song(app)?;
    if song.arrangement.is_empty() {
        return Err(validation_failed("the arrangement has no slots"));
    }
    let play_start = song.playback.play_start;
    let play_end = song.playback.play_end;
    if play_start > play_end || play_end >= song.arrangement.len() {
        return Err(validation_failed(format!(
            "the play range {play_start}..={play_end} does not fit {} arrangement slot(s)",
            song.arrangement.len()
        )));
    }
    let compiled = compile::compile(song)
        .map_err(|error| validation_failed(format!("could not compile song: {error}")))?;
    // Slot offsets index in-bounds here: the range was checked against
    // the arrangement, and offsets carry one entry per slot plus the end.
    let start_tick = compiled.slot_tick_offsets[play_start];
    let end_tick = compiled.slot_tick_offsets[play_end + 1];
    let has_timing_overrides = song.arrangement[play_start..=play_end]
        .iter()
        .filter_map(|pattern_id| song.pattern(*pattern_id))
        .flat_map(|pattern| pattern.steps.iter())
        .any(|step| step.speed.is_some() || step.step.is_some());
    let speed = song.generator.speed;
    let step = song.generator.step;
    Ok(OperationOutput::SongDuration {
        bpm: bpm(speed),
        speed,
        meter: song.generator.meter,
        step,
        seconds_per_bar: 16.0 * f64::from(speed) / (TICKS_PER_SECOND * f64::from(step)),
        play_start,
        play_end,
        play_range_bars: play_end - play_start + 1,
        estimated_seconds: (end_tick - start_tick) as f64 / TICKS_PER_SECOND,
        looping: song.playback.looping,
        has_timing_overrides,
    })
}
