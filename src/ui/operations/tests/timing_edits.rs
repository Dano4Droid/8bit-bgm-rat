//! Step timing and lane-control overrides (ticket 05): field-wise
//! set/clear, validation, and the params-popup session snapshot rule.

use super::app_with_pattern;
use crate::model::ids::PatternId;
use crate::model::step::{Lane, LaneStep, Meter};
use crate::ui::operations::{OperationOutput, OperationRequest, OverrideField, execute};

fn clean(app: &mut crate::ui::App) {
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
}

fn lane_cell(app: &crate::ui::App, id: PatternId, step: usize, lane: Lane) -> LaneStep {
    *app.song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern")
        .steps[step]
        .lane(lane)
}

#[test]
fn setting_step_timing_sets_and_clears_single_fields() {
    let (_directory, mut app, id) = app_with_pattern();
    clean(&mut app);

    let output = execute(
        &mut app,
        OperationRequest::SetStepTiming {
            pattern_id: id,
            step: 4,
            speed: OverrideField::Set(200),
            meter: OverrideField::Unchanged,
            step_denominator: OverrideField::Unchanged,
        },
    )
    .expect("speed set succeeds");
    let step = &app
        .song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern")
        .steps[4];
    assert_eq!(step.speed, Some(200));
    let OperationOutput::StepTimingUpdated {
        speed,
        meter,
        step_denominator,
        changed,
        ..
    } = &output
    else {
        panic!("expected a timing result, got {output:?}");
    };
    assert_eq!(
        (*speed, *meter, *step_denominator, *changed),
        (Some(200), None, None, true)
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert!(output.summary().is_some());

    // The same values again are a no-op.
    let output = execute(
        &mut app,
        OperationRequest::SetStepTiming {
            pattern_id: id,
            step: 4,
            speed: OverrideField::Set(200),
            meter: OverrideField::Unchanged,
            step_denominator: OverrideField::Unchanged,
        },
    )
    .expect("same timing succeeds");
    assert_eq!(output.summary(), None);
    assert_eq!(app.undo.len(), 1);

    execute(
        &mut app,
        OperationRequest::SetStepTiming {
            pattern_id: id,
            step: 4,
            speed: OverrideField::Clear,
            meter: OverrideField::Unchanged,
            step_denominator: OverrideField::Set(8),
        },
    )
    .expect("clear + set succeeds");
    let step = &app
        .song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern")
        .steps[4];
    assert_eq!((step.speed, step.step), (None, Some(8)));

    // Meter may only be set on a bar start, exactly as the popup refuses it.
    let error = execute(
        &mut app,
        OperationRequest::SetStepTiming {
            pattern_id: id,
            step: 4,
            speed: OverrideField::Unchanged,
            meter: OverrideField::Set(Meter::COMMON),
            step_denominator: OverrideField::Unchanged,
        },
    )
    .expect_err("meter off a bar start refuses");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(error.message(), "Beat can only change on a bar start");

    execute(
        &mut app,
        OperationRequest::SetStepTiming {
            pattern_id: id,
            step: 0,
            speed: OverrideField::Unchanged,
            meter: OverrideField::Set(Meter { num: 3, den: 4 }),
            step_denominator: OverrideField::Unchanged,
        },
    )
    .expect("meter on step 0 succeeds");

    for bad in [
        OperationRequest::SetStepTiming {
            pattern_id: id,
            step: 0,
            speed: OverrideField::Set(119),
            meter: OverrideField::Unchanged,
            step_denominator: OverrideField::Unchanged,
        },
        OperationRequest::SetStepTiming {
            pattern_id: id,
            step: 0,
            speed: OverrideField::Unchanged,
            meter: OverrideField::Set(Meter { num: 3, den: 5 }),
            step_denominator: OverrideField::Unchanged,
        },
        OperationRequest::SetStepTiming {
            pattern_id: id,
            step: 0,
            speed: OverrideField::Unchanged,
            meter: OverrideField::Unchanged,
            step_denominator: OverrideField::Set(5),
        },
    ] {
        let error = execute(&mut app, bad).expect_err("out-of-range timing refuses");
        assert_eq!(error.code(), "validation_failed", "{error}");
    }
}

#[test]
fn setting_lane_controls_validates_tone_volume_and_gate() {
    let (_directory, mut app, id) = app_with_pattern();
    clean(&mut app);
    let tone_id = app
        .song
        .as_ref()
        .expect("song")
        .libraries
        .tones
        .first()
        .expect("a builtin tone")
        .id;

    let output = execute(
        &mut app,
        OperationRequest::SetLaneControls {
            pattern_id: id,
            step: 0,
            lane: Lane::Melody,
            tone: OverrideField::Set(tone_id),
            volume: OverrideField::Set(5),
            gate: OverrideField::Set(9),
        },
    )
    .expect("controls set succeeds");
    let cell = lane_cell(&app, id, 0, Lane::Melody);
    assert_eq!(
        (cell.tone, cell.volume, cell.gate),
        (Some(tone_id), Some(5), Some(9))
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert!(output.summary().is_some());

    execute(
        &mut app,
        OperationRequest::SetLaneControls {
            pattern_id: id,
            step: 0,
            lane: Lane::Melody,
            tone: OverrideField::Clear,
            volume: OverrideField::Clear,
            gate: OverrideField::Clear,
        },
    )
    .expect("controls clear succeeds");
    let cell = lane_cell(&app, id, 0, Lane::Melody);
    assert_eq!((cell.tone, cell.volume, cell.gate), (None, None, None));

    let error = execute(
        &mut app,
        OperationRequest::SetLaneControls {
            pattern_id: id,
            step: 0,
            lane: Lane::Melody,
            tone: OverrideField::Set(999_999),
            volume: OverrideField::Unchanged,
            gate: OverrideField::Unchanged,
        },
    )
    .expect_err("unknown tone refuses");
    assert_eq!(error.code(), "not_found");

    for bad_volume in [0u8, 8] {
        let error = execute(
            &mut app,
            OperationRequest::SetLaneControls {
                pattern_id: id,
                step: 0,
                lane: Lane::Melody,
                tone: OverrideField::Unchanged,
                volume: OverrideField::Set(bad_volume),
                gate: OverrideField::Unchanged,
            },
        )
        .expect_err("volume out of range refuses");
        assert_eq!(error.code(), "validation_failed");
    }
    let error = execute(
        &mut app,
        OperationRequest::SetLaneControls {
            pattern_id: id,
            step: 0,
            lane: Lane::Melody,
            tone: OverrideField::Unchanged,
            volume: OverrideField::Unchanged,
            gate: OverrideField::Set(17),
        },
    )
    .expect_err("gate out of range refuses");
    assert_eq!(error.code(), "validation_failed");
}

#[test]
fn timing_and_control_session_applies_share_the_sessions_single_snapshot() {
    use super::super::timing_ops;
    let (_directory, mut app, id) = app_with_pattern();
    clean(&mut app);
    // The params popup pushes once per session (handler-owned).
    app.push_undo();

    timing_ops::set_step_timing_session(
        &mut app,
        id,
        0,
        OverrideField::Set(200),
        OverrideField::Unchanged,
        OverrideField::Unchanged,
    )
    .expect("session timing succeeds");
    timing_ops::set_lane_controls_session(
        &mut app,
        id,
        0,
        Lane::Melody,
        OverrideField::Unchanged,
        OverrideField::Set(3),
        OverrideField::Unchanged,
    )
    .expect("session controls succeeds");
    timing_ops::set_step_timing_session(
        &mut app,
        id,
        0,
        OverrideField::Set(208),
        OverrideField::Unchanged,
        OverrideField::Unchanged,
    )
    .expect("second session timing succeeds");

    assert_eq!(
        app.undo.len(),
        1,
        "one snapshot for the whole popup session"
    );
    assert!(app.dirty);
    let step = &app
        .song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern")
        .steps[0];
    assert_eq!(step.speed, Some(208));
    assert_eq!(step.melody.volume, Some(3));
}
