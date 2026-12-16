//! Step/lane edits (ticket 05): lane notes, clears, timing overrides, lane
//! controls, range delete/transpose — undo/dirty rules (including the
//! transpose carve-out), summaries and structured errors.

use super::app_with_pattern;
use crate::model::ids::PatternId;
use crate::model::note::{DrumKey, LaneNote};
use crate::model::step::{Lane, LaneStep, Meter};
use crate::ui::operations::{OperationOutput, OperationRequest, execute};

fn lane_cell(app: &crate::ui::App, id: PatternId, step: usize, lane: Lane) -> LaneStep {
    *app.song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern")
        .steps[step]
        .lane(lane)
}

fn set_cell(app: &mut crate::ui::App, id: PatternId, step: usize, lane: Lane, cell: LaneStep) {
    let pattern = app
        .song
        .as_mut()
        .expect("song")
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern");
    *pattern.steps[step].lane_mut(lane) = cell;
}

fn clean(app: &mut crate::ui::App) {
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    app.song.as_mut().expect("song").arrangement.clear();
    app.song.as_mut().expect("song").playback.play_start = 0;
    app.song.as_mut().expect("song").playback.play_end = 0;
}

#[test]
fn setting_a_lane_note_takes_one_snapshot_only_when_the_note_changes() {
    let (_directory, mut app, id) = app_with_pattern();
    clean(&mut app);

    let output = execute(
        &mut app,
        OperationRequest::SetStepLaneNote {
            pattern_id: id,
            step: 0,
            lane: Lane::Melody,
            note: LaneNote::Pitch(36),
        },
    )
    .expect("note set succeeds");
    assert_eq!(
        lane_cell(&app, id, 0, Lane::Melody).note,
        LaneNote::Pitch(36)
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    let name = app
        .song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern")
        .name
        .clone();
    assert_eq!(
        output.summary(),
        Some(format!(
            "Set melody step 0 of pattern \"{name}\" to pitch 36"
        ))
    );

    // Writing the same note again is a no-op.
    let output = execute(
        &mut app,
        OperationRequest::SetStepLaneNote {
            pattern_id: id,
            step: 0,
            lane: Lane::Melody,
            note: LaneNote::Pitch(36),
        },
    )
    .expect("same note succeeds");
    assert_eq!(output.summary(), None);
    assert_eq!(app.undo.len(), 1);

    // Lane controls survive a note write, exactly like grid entry.
    set_cell(
        &mut app,
        id,
        1,
        Lane::Bass,
        LaneStep {
            note: LaneNote::Pitch(30),
            tone: Some(0),
            volume: Some(5),
            gate: Some(9),
        },
    );
    clean(&mut app);
    execute(
        &mut app,
        OperationRequest::SetStepLaneNote {
            pattern_id: id,
            step: 1,
            lane: Lane::Bass,
            note: LaneNote::Rest,
        },
    )
    .expect("rest succeeds");
    let cell = lane_cell(&app, id, 1, Lane::Bass);
    assert_eq!(cell.note, LaneNote::Rest);
    assert_eq!(cell.volume, Some(5), "controls are preserved");

    let error = execute(
        &mut app,
        OperationRequest::SetStepLaneNote {
            pattern_id: id,
            step: 16,
            lane: Lane::Melody,
            note: LaneNote::Pitch(36),
        },
    )
    .expect_err("step past the bar refuses");
    assert_eq!(error.code(), "validation_failed");

    let error = execute(
        &mut app,
        OperationRequest::SetStepLaneNote {
            pattern_id: id,
            step: 0,
            lane: Lane::Melody,
            note: LaneNote::Pitch(60),
        },
    )
    .expect_err("pitch past 59 refuses");
    assert_eq!(error.code(), "validation_failed");

    let error = execute(
        &mut app,
        OperationRequest::SetStepLaneNote {
            pattern_id: 999,
            step: 0,
            lane: Lane::Melody,
            note: LaneNote::Pitch(36),
        },
    )
    .expect_err("missing pattern refuses");
    assert_eq!(error.code(), "not_found");
}

#[test]
fn a_drum_note_needs_a_mapped_instrument_in_the_song_library() {
    let (_directory, mut app, id) = app_with_pattern();
    clean(&mut app);
    app.song
        .as_mut()
        .expect("song")
        .libraries
        .instruments
        .clear();

    let error = execute(
        &mut app,
        OperationRequest::SetStepLaneNote {
            pattern_id: id,
            step: 0,
            lane: Lane::Drums,
            note: LaneNote::DrumKey(DrumKey::new(1).expect("key")),
        },
    )
    .expect_err("unmapped drum key refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(app.undo.is_empty() && !app.dirty);
}

#[test]
fn clearing_a_lane_resets_the_whole_cell_only_when_it_differs() {
    let (_directory, mut app, id) = app_with_pattern();
    clean(&mut app);
    set_cell(
        &mut app,
        id,
        2,
        Lane::Melody,
        LaneStep {
            note: LaneNote::Pitch(30),
            tone: Some(0),
            volume: Some(5),
            gate: Some(9),
        },
    );

    let output = execute(
        &mut app,
        OperationRequest::ClearStepLane {
            pattern_id: id,
            step: 2,
            lane: Lane::Melody,
        },
    )
    .expect("clear succeeds");
    assert_eq!(lane_cell(&app, id, 2, Lane::Melody), LaneStep::hold());
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert!(output.summary().is_some());

    let output = execute(
        &mut app,
        OperationRequest::ClearStepLane {
            pattern_id: id,
            step: 2,
            lane: Lane::Melody,
        },
    )
    .expect("clearing a held cell succeeds");
    assert_eq!(output.summary(), None);
    assert_eq!(app.undo.len(), 1, "no snapshot for an already-held cell");
}

#[test]
fn clearing_step_timing_drops_all_three_overrides_at_once() {
    let (_directory, mut app, id) = app_with_pattern();
    clean(&mut app);
    {
        let pattern = app
            .song
            .as_mut()
            .expect("song")
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .expect("pattern");
        pattern.steps[4].speed = Some(200);
        pattern.steps[4].meter = Some(Meter::COMMON);
        pattern.steps[4].step = Some(8);
    }

    execute(
        &mut app,
        OperationRequest::ClearStepTiming {
            pattern_id: id,
            step: 4,
        },
    )
    .expect("timing clear succeeds");
    let step = &app
        .song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern")
        .steps[4];
    assert_eq!((step.speed, step.meter, step.step), (None, None, None));
    assert_eq!(app.undo.len(), 1);

    let output = execute(
        &mut app,
        OperationRequest::ClearStepTiming {
            pattern_id: id,
            step: 4,
        },
    )
    .expect("clearing inherited timing succeeds");
    assert_eq!(output.summary(), None);
    assert_eq!(app.undo.len(), 1);
}

#[test]
fn deleting_a_step_range_clears_lanes_and_timing_but_keeps_step_zero_timing() {
    let (_directory, mut app, id) = app_with_pattern();
    clean(&mut app);
    {
        let pattern = app
            .song
            .as_mut()
            .expect("song")
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .expect("pattern");
        pattern.steps[0].speed = Some(200);
        pattern.steps[0].melody = LaneStep::pitch(30);
        pattern.steps[1].speed = Some(210);
        pattern.steps[1].bass = LaneStep::pitch(31);
        pattern.steps[2].melody = LaneStep::pitch(32);
    }

    let output = execute(
        &mut app,
        OperationRequest::DeleteStepRange {
            pattern_id: id,
            start_step: 0,
            end_step: 2,
            lanes: vec![Lane::Melody, Lane::Bass],
            include_timing: true,
        },
    )
    .expect("range delete succeeds");

    let pattern = app
        .song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern");
    assert_eq!(pattern.steps[0].speed, Some(200), "step-0 timing survives");
    assert_eq!(pattern.steps[0].melody, LaneStep::hold());
    assert_eq!(pattern.steps[1].speed, None);
    assert_eq!(pattern.steps[1].bass, LaneStep::hold());
    assert_eq!(pattern.steps[2].melody, LaneStep::hold());
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert!(output.summary().is_some());

    // Like the manual block delete, a second delete still snapshots + dirties.
    app.dirty = false;
    execute(
        &mut app,
        OperationRequest::DeleteStepRange {
            pattern_id: id,
            start_step: 0,
            end_step: 2,
            lanes: vec![Lane::Melody, Lane::Bass],
            include_timing: true,
        },
    )
    .expect("second delete succeeds");
    assert_eq!(app.undo.len(), 2, "block delete always snapshots");
    assert!(app.dirty);

    let error = execute(
        &mut app,
        OperationRequest::DeleteStepRange {
            pattern_id: id,
            start_step: 3,
            end_step: 2,
            lanes: vec![Lane::Melody],
            include_timing: false,
        },
    )
    .expect_err("reversed range refuses");
    assert_eq!(error.code(), "validation_failed");
    let error = execute(
        &mut app,
        OperationRequest::DeleteStepRange {
            pattern_id: id,
            start_step: 0,
            end_step: 16,
            lanes: vec![Lane::Melody],
            include_timing: false,
        },
    )
    .expect_err("range past the bar refuses");
    assert_eq!(error.code(), "validation_failed");
    let error = execute(
        &mut app,
        OperationRequest::DeleteStepRange {
            pattern_id: id,
            start_step: 0,
            end_step: 1,
            lanes: vec![],
            include_timing: false,
        },
    )
    .expect_err("an empty lane selection with no timing refuses");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(app.undo.len(), 2, "refused deletes take no snapshot");
}

#[test]
fn transposing_clamps_pitches_marks_dirty_without_a_snapshot_and_refuses_while_playing() {
    let (_directory, mut app, id) = app_with_pattern();
    clean(&mut app);
    set_cell(&mut app, id, 0, Lane::Melody, LaneStep::pitch(58));
    set_cell(&mut app, id, 1, Lane::Bass, LaneStep::pitch(2));
    set_cell(&mut app, id, 2, Lane::Melody, LaneStep::hold());

    let output = execute(
        &mut app,
        OperationRequest::TransposeStepRange {
            pattern_id: id,
            start_step: 0,
            end_step: 2,
            lanes: vec![Lane::Melody, Lane::Bass],
            delta: 5,
        },
    )
    .expect("transpose succeeds");
    assert_eq!(
        lane_cell(&app, id, 0, Lane::Melody).note,
        LaneNote::Pitch(59),
        "clamped at 59"
    );
    assert_eq!(lane_cell(&app, id, 1, Lane::Bass).note, LaneNote::Pitch(7));
    assert!(app.undo.is_empty(), "the carve-out takes no snapshot");
    assert!(app.dirty, "dirty only because pitches moved");
    let OperationOutput::StepRangeTransposed { changed_count, .. } = &output else {
        panic!("expected a transposed result, got {output:?}");
    };
    assert_eq!(*changed_count, 2);
    assert!(output.summary().is_some());

    // No pitch changes: no dirty mark, no summary.
    app.dirty = false;
    let output = execute(
        &mut app,
        OperationRequest::TransposeStepRange {
            pattern_id: id,
            start_step: 2,
            end_step: 2,
            lanes: vec![Lane::Melody],
            delta: 1,
        },
    )
    .expect("empty transpose succeeds");
    assert_eq!(output.summary(), None);
    assert!(!app.dirty);

    let error = execute(
        &mut app,
        OperationRequest::TransposeStepRange {
            pattern_id: id,
            start_step: 0,
            end_step: 0,
            lanes: vec![],
            delta: 1,
        },
    )
    .expect_err("an empty lane selection refuses");
    assert_eq!(error.code(), "validation_failed");

    // While the song transport runs, transpose refuses like the manual key.
    app.song.as_mut().expect("song").arrangement = vec![id];
    app.toggle_song_transport();
    assert!(app.is_playing(), "transport running");
    let error = execute(
        &mut app,
        OperationRequest::TransposeStepRange {
            pattern_id: id,
            start_step: 0,
            end_step: 0,
            lanes: vec![Lane::Melody],
            delta: 1,
        },
    )
    .expect_err("transpose while playing refuses");
    assert_eq!(error.code(), "forbidden");
    assert_eq!(
        lane_cell(&app, id, 0, Lane::Melody).note,
        LaneNote::Pitch(59)
    );
}
