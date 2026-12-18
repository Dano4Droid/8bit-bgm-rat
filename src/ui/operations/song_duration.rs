//! Shared play-range duration measurement.
//!
//! `get_song_duration` and `analyze_song` both report this one object, so the
//! two read surfaces cannot drift. The estimate walks the compiler's slot tick
//! offsets, letting per-step speed/step overrides count exactly as they play.

use crate::audio::TICKS_PER_SECOND;
use crate::model::song::Song;
use crate::model::step::Meter;
use crate::tracker::compile;

use super::super::tracker::bpm;

/// The exact duration object both reads report.
#[derive(Debug, Clone, PartialEq)]
pub struct SongDurationFacts {
    pub bpm: u16,
    pub speed: u16,
    pub meter: Meter,
    pub step: u8,
    pub seconds_per_bar: f64,
    pub play_start: usize,
    pub play_end: usize,
    pub play_range_bars: usize,
    pub estimated_seconds: f64,
    pub looping: bool,
    pub has_timing_overrides: bool,
}

/// The valid play range shared by duration measurement and loop-seam
/// detection: the arrangement is non-empty and `play_start <= play_end <
/// arrangement.len()`.
pub(crate) fn play_range(song: &Song) -> Option<(usize, usize)> {
    let play_start = song.playback.play_start;
    let play_end = song.playback.play_end;
    if song.arrangement.is_empty() || play_start > play_end || play_end >= song.arrangement.len() {
        return None;
    }
    Some((play_start, play_end))
}

/// Measure the song's play range. The error is the validation reason
/// `get_song_duration` reports; analyze treats it as an unmeasurable song.
pub(crate) fn measure(song: &Song) -> Result<SongDurationFacts, String> {
    let (play_start, play_end) = play_range(song).ok_or_else(|| {
        if song.arrangement.is_empty() {
            "the arrangement has no slots".to_owned()
        } else {
            format!(
                "the play range {}..={} does not fit {} arrangement slot(s)",
                song.playback.play_start,
                song.playback.play_end,
                song.arrangement.len()
            )
        }
    })?;
    let compiled =
        compile::compile(song).map_err(|error| format!("could not compile song: {error}"))?;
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
    Ok(SongDurationFacts {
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

/// Measure the open song for the transport line through the app's derived
/// cache. A failed measurement is `None`, so the status line omits the
/// segment instead of showing a stale or fabricated figure.
pub(crate) fn measure_transport(app: &crate::ui::app::App) -> Option<SongDurationFacts> {
    let song = app.song.as_ref()?;
    app.derived().duration(song, app.document_revision()).ok()
}

/// The transport line's `~m:ss` segment from `estimated_seconds`: total
/// minutes (which may exceed 59), seconds zero-padded, rounded to the
/// nearest whole second with exact halves up.
pub(crate) fn format_transport(estimated_seconds: f64) -> String {
    // `f64::round` rounds exact halves away from zero, i.e. up for these
    // positive durations: 19.5 s rounds to 20 s as the spec pins.
    let seconds = estimated_seconds.round() as u64;
    format!("~{}:{:02}", seconds / 60, seconds % 60)
}
