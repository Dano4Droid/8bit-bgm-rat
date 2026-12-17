//! Duration reads (R1) at the operation seam: song-default tempo figures,
//! the compiled play-range length, guard order and side-effect freedom.
//! Expected seconds are hand-computed tick totals (120 ticks/second, one
//! slot = 16 steps), never recomputed through the compiler.

use super::super::support::pattern_mut;
use super::app_with_pattern;
use crate::model::step::Meter;
use crate::ui::operations::{OperationOutput, OperationRequest, execute};

/// An app whose song runs at speed 240, step 16, 4/4: 15 ticks per step,
/// 240 ticks (2.0 s) per slot. One pattern, one arrangement slot.
fn duration_app() -> (
    tempfile::TempDir,
    crate::ui::App,
    crate::model::ids::PatternId,
) {
    let (directory, mut app, id) = app_with_pattern();
    let song = app.song.as_mut().expect("open song");
    song.generator.speed = 240;
    song.generator.step = 16;
    song.generator.meter = Meter { num: 4, den: 4 };
    song.arrangement = vec![id];
    song.playback.play_start = 0;
    song.playback.play_end = 0;
    song.playback.looping = true;
    (directory, app, id)
}

#[derive(Debug, PartialEq)]
struct DurationFields {
    bpm: u16,
    speed: u16,
    meter: Meter,
    step: u8,
    seconds_per_bar: f64,
    play_start: usize,
    play_end: usize,
    play_range_bars: usize,
    estimated_seconds: f64,
    looping: bool,
    has_timing_overrides: bool,
}

fn duration_fields(output: &OperationOutput) -> DurationFields {
    let OperationOutput::SongDuration {
        bpm,
        speed,
        meter,
        step,
        seconds_per_bar,
        play_start,
        play_end,
        play_range_bars,
        estimated_seconds,
        looping,
        has_timing_overrides,
    } = output
    else {
        panic!("expected a duration result, got {output:?}");
    };
    DurationFields {
        bpm: *bpm,
        speed: *speed,
        meter: *meter,
        step: *step,
        seconds_per_bar: *seconds_per_bar,
        play_start: *play_start,
        play_end: *play_end,
        play_range_bars: *play_range_bars,
        estimated_seconds: *estimated_seconds,
        looping: *looping,
        has_timing_overrides: *has_timing_overrides,
    }
}

fn read_duration(app: &mut crate::ui::App) -> OperationOutput {
    execute(app, OperationRequest::GetSongDuration).expect("duration read")
}

#[test]
fn duration_anchor_reports_bpm_defaults_and_compiled_length() {
    let (_directory, mut app, id) = duration_app();
    app.song.as_mut().expect("song").arrangement = vec![id; 10];
    app.song.as_mut().expect("song").playback.play_end = 9;

    let output = read_duration(&mut app);
    assert_eq!(
        duration_fields(&output),
        DurationFields {
            bpm: 120,
            speed: 240,
            meter: Meter { num: 4, den: 4 },
            step: 16,
            seconds_per_bar: 2.0,
            play_start: 0,
            play_end: 9,
            play_range_bars: 10,
            estimated_seconds: 20.0,
            looping: true,
            has_timing_overrides: false,
        }
    );
    assert_eq!(output.summary(), None);
}

#[test]
fn step_zero_speed_override_moves_estimate_not_song_defaults() {
    let (_directory, mut app, id) = duration_app();
    // Speed 120 from step 0: 360 units/step = 7.5 ticks/step, 120 ticks
    // (1.0 s) per slot instead of the default 240 ticks (2.0 s).
    pattern_mut(&mut app, id).expect("pattern").steps[0].speed = Some(120);

    let output = read_duration(&mut app);
    assert_eq!(
        duration_fields(&output),
        DurationFields {
            bpm: 120,
            speed: 240,
            meter: Meter { num: 4, den: 4 },
            step: 16,
            seconds_per_bar: 2.0,
            play_start: 0,
            play_end: 0,
            play_range_bars: 1,
            estimated_seconds: 1.0,
            looping: true,
            has_timing_overrides: true,
        }
    );
}

#[test]
fn mid_pattern_step_denominator_override_moves_estimate() {
    let (_directory, mut app, id) = duration_app();
    // Step denominator 8 from step 8: steps 0..8 at 15 ticks, steps 8..16
    // at 30 ticks: 120 + 240 = 360 ticks = 3.0 s.
    pattern_mut(&mut app, id).expect("pattern").steps[8].step = Some(8);

    let output = read_duration(&mut app);
    let fields = duration_fields(&output);
    assert_eq!(fields.estimated_seconds, 3.0, "{fields:?}");
    assert_eq!(fields.seconds_per_bar, 2.0, "stays theoretical");
    assert!(fields.has_timing_overrides, "step override flags");
}

#[test]
fn meter_only_override_is_excluded_from_timing_flag() {
    let (_directory, mut app, id) = duration_app();
    pattern_mut(&mut app, id).expect("pattern").steps[0].meter = Some(Meter { num: 3, den: 4 });

    let output = read_duration(&mut app);
    let fields = duration_fields(&output);
    assert_eq!(
        fields.estimated_seconds, 2.0,
        "meter cannot move it: {fields:?}"
    );
    assert!(!fields.has_timing_overrides, "meter-only must not flag");
}

#[test]
fn play_range_slice_measures_only_the_slice() {
    let (_directory, mut app, id) = duration_app();
    // A second pattern carrying a step-0 speed override (1.0 s slots),
    // played between two plain slots (2.0 s): [plain, override, plain].
    let mut override_pattern = app
        .song
        .as_ref()
        .expect("song")
        .patterns
        .iter()
        .find(|pattern| pattern.id == id)
        .expect("pattern")
        .clone();
    override_pattern.id = 2;
    override_pattern.steps[0].speed = Some(120);
    let song = app.song.as_mut().expect("song");
    song.patterns.push(override_pattern);
    song.arrangement = vec![id, 2, id];

    song.playback.play_start = 1;
    song.playback.play_end = 1;
    let output = read_duration(&mut app);
    let fields = duration_fields(&output);
    assert_eq!(fields.play_start, 1, "echoed: {fields:?}");
    assert_eq!(fields.play_end, 1, "echoed: {fields:?}");
    assert_eq!(fields.play_range_bars, 1);
    assert_eq!(fields.estimated_seconds, 1.0, "only the override slot");
    assert!(fields.has_timing_overrides, "inside the slice flags");

    // The same song sliced to the plain first slot only: the override
    // outside the range neither moves the estimate nor flags.
    app.song.as_mut().expect("song").playback.play_end = 0;
    app.song.as_mut().expect("song").playback.play_start = 0;
    let output = read_duration(&mut app);
    let fields = duration_fields(&output);
    assert_eq!(fields.estimated_seconds, 2.0, "only the plain slot");
    assert!(!fields.has_timing_overrides, "outside must not flag");
}

#[test]
fn empty_arrangement_is_validation_failed_never_a_measurement() {
    let (_directory, mut app, _id) = duration_app();
    app.song.as_mut().expect("song").arrangement.clear();

    let error = execute(&mut app, OperationRequest::GetSongDuration)
        .expect_err("empty arrangement refuses");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(error.message(), "the arrangement has no slots");
}

#[test]
fn inconsistent_play_range_is_validation_failed() {
    let (_directory, mut app, _id) = duration_app();
    let song = app.song.as_mut().expect("song");
    song.playback.play_start = 1;
    song.playback.play_end = 0;

    let error =
        execute(&mut app, OperationRequest::GetSongDuration).expect_err("reversed range refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(error.message().contains("play range"), "{error:?}");

    let (_directory, mut app, _id) = duration_app();
    app.song.as_mut().expect("song").playback.play_end = 7;
    let error = execute(&mut app, OperationRequest::GetSongDuration)
        .expect_err("range past the arrangement refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(error.message().contains("play range"), "{error:?}");
}

#[test]
fn compile_failure_is_validation_failed_naming_the_failure() {
    let (_directory, mut app, _id) = duration_app();
    app.song.as_mut().expect("song").arrangement = vec![999];

    let error = execute(&mut app, OperationRequest::GetSongDuration)
        .expect_err("uncompilable song refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(error.message().contains("999"), "failure named: {error:?}");
}

#[test]
fn duration_without_open_song_is_not_found() {
    let (_directory, mut app, _id) = duration_app();
    app.song = None;

    let error =
        execute(&mut app, OperationRequest::GetSongDuration).expect_err("no open song refuses");
    assert_eq!(error.code(), "not_found");
}

#[test]
fn duration_read_is_side_effect_free() {
    let (_directory, mut app, _id) = duration_app();
    let undo_before = app.undo.len();

    let output = read_duration(&mut app);
    assert_eq!(output.summary(), None);
    assert_eq!(app.undo.len(), undo_before);
    assert!(!app.dirty);
}

#[test]
fn generator_read_gains_top_level_bpm_beside_the_unchanged_block() {
    let (_directory, mut app, _id) = duration_app();

    let output = execute(&mut app, OperationRequest::GetSongGenerator).expect("generator read");
    let OperationOutput::SongGeneratorSnapshot { generator, bpm } = &output else {
        panic!("expected a generator snapshot, got {output:?}");
    };
    assert_eq!(*bpm, 120);
    assert_eq!(generator.speed, 240);
    assert_eq!(
        *generator,
        app.song.as_ref().expect("song").generator,
        "generator block unchanged"
    );
    assert_eq!(output.summary(), None);

    // Zero speed derives bpm 0, mirroring the checked derivation.
    app.song.as_mut().expect("song").generator.speed = 0;
    let output = execute(&mut app, OperationRequest::GetSongGenerator)
        .expect("generator read at zero speed");
    let OperationOutput::SongGeneratorSnapshot { bpm, .. } = &output else {
        panic!("expected a generator snapshot, got {output:?}");
    };
    assert_eq!(*bpm, 0);
}
