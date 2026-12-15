//! Step-0 timing-override clearing from the Params popup and the control-block
//! grid, plus the layout, lane and anchored-range behaviour it must not disturb.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, lane, open_tracker, press, press_with};
use crate::model::layout::Layout;
use crate::model::note::LaneNote;
use crate::model::song::PATTERN_STEPS;
use crate::model::step::{Lane, LaneStep, Meter};

type Timing = (Option<u16>, Option<Meter>, Option<u8>);

fn timing(app: &crate::ui::App, id: u64, step: usize) -> Timing {
    let row = &app.song.as_ref().unwrap().pattern(id).unwrap().steps[step];
    (row.speed, row.meter, row.step)
}

fn pattern_mut(app: &mut crate::ui::App, id: u64) -> &mut crate::model::song::Pattern {
    app.song
        .as_mut()
        .unwrap()
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .unwrap()
}

/// Give `step` a full set of timing overrides distinct from the song default.
fn set_timing(app: &mut crate::ui::App, id: u64, step: usize) {
    let row = &mut pattern_mut(app, id).steps[step];
    row.speed = Some(200);
    row.meter = Some(Meter { num: 3, den: 4 });
    row.step = Some(8);
}

fn place_cursor(app: &mut crate::ui::App, column: usize, step: usize) {
    let tracker = app.tracker.as_mut().unwrap();
    tracker.column = column;
    tracker.cursor_step = step;
    tracker.range_anchor = None;
}

/// Open the Params popup on the control block (or the lane column when
/// `column != 0`) focused on `row`: 0 speed, 1 meter, 2 step, 3 layout;
/// on a lane 0 tone, 1 volume, 2 gate.
fn open_params_at(app: &mut crate::ui::App, column: usize, step: usize, row: usize) {
    place_cursor(app, column, step);
    press(app, KeyCode::Char(';'));
    let params = app
        .tracker
        .as_mut()
        .unwrap()
        .params
        .as_mut()
        .expect("params popup opens");
    params.row = row;
}

fn undo(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('z'), KeyModifiers::CONTROL);
}

fn redo(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('y'), KeyModifiers::CONTROL);
}

#[test]
fn step_zero_params_backspace_clears_only_the_focused_timing_row() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    set_timing(&mut app, id, 0);
    pattern_mut(&mut app, id).layout = Some(Layout::DRUMS);
    pattern_mut(&mut app, id).steps[0].melody = LaneStep::pitch(30);
    app.dirty = false;
    assert_eq!(app.undo.len(), 0);

    open_params_at(&mut app, 0, 0, 0);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        timing(&app, id, 0),
        (None, Some(Meter { num: 3, den: 4 }), Some(8)),
        "speed row clears only speed"
    );
    assert_eq!(app.undo.len(), 1, "first clear pushes the session snapshot");
    assert!(app.is_dirty());

    // Later clears in the same session coalesce into that snapshot.
    app.tracker.as_mut().unwrap().params.as_mut().unwrap().row = 1;
    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        timing(&app, id, 0),
        (None, None, Some(8)),
        "meter row clears only meter"
    );
    let params = app.tracker.as_mut().unwrap().params.as_mut().unwrap();
    params.row = 2;
    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        timing(&app, id, 0),
        (None, None, None),
        "step row clears step"
    );
    assert_eq!(app.undo.len(), 1, "later clears coalesce into the session");

    let pattern = app.song.as_ref().unwrap().pattern(id).unwrap();
    assert_eq!(pattern.layout, Some(Layout::DRUMS), "layout is untouched");
    assert_eq!(pattern.steps[0].melody.note, LaneNote::Pitch(30));

    press(&mut app, KeyCode::Esc);
    undo(&mut app);
    assert_eq!(
        timing(&app, id, 0),
        (Some(200), Some(Meter { num: 3, den: 4 }), Some(8)),
        "undo restores every cleared step-0 override"
    );
    redo(&mut app);
    assert_eq!(
        timing(&app, id, 0),
        (None, None, None),
        "redo clears them again"
    );
}

#[test]
fn step_zero_params_clear_of_an_inherited_field_still_snapshots_and_dirties_once() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    assert_eq!(timing(&app, id, 0), (None, None, None));
    app.dirty = false;

    open_params_at(&mut app, 0, 0, 0);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(timing(&app, id, 0), (None, None, None));
    assert_eq!(
        app.undo.len(),
        1,
        "first clear snapshots even when already inherited"
    );
    assert!(app.is_dirty(), "first clear marks edited");

    press(&mut app, KeyCode::Backspace);
    let params = app.tracker.as_mut().unwrap().params.as_mut().unwrap();
    params.row = 1;
    press(&mut app, KeyCode::Backspace);
    assert_eq!(app.undo.len(), 1, "later clears coalesce into the session");
}

#[test]
fn step_zero_params_layout_clear_keeps_timing_unchanged() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    set_timing(&mut app, id, 0);
    pattern_mut(&mut app, id).layout = Some(Layout::DRUMS);
    app.dirty = false;

    open_params_at(&mut app, 0, 0, 3);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        app.song.as_ref().unwrap().pattern(id).unwrap().layout,
        None,
        "layout row still clears the layout override"
    );
    assert_eq!(
        timing(&app, id, 0),
        (Some(200), Some(Meter { num: 3, den: 4 }), Some(8)),
        "layout clearing leaves timing alone"
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.is_dirty());
}

#[test]
fn step_zero_params_lane_clear_keeps_note_and_other_lane_fields() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    pattern_mut(&mut app, id).steps[0].melody = LaneStep {
        note: LaneNote::Pitch(30),
        tone: Some(4),
        volume: Some(6),
        gate: Some(10),
    };
    app.dirty = false;

    open_params_at(&mut app, 1, 0, 1);
    assert_eq!(
        app.tracker.as_ref().unwrap().cursor_lane(),
        Some(Lane::Melody)
    );
    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        lane(&app, id, 0, Lane::Melody),
        LaneStep {
            note: LaneNote::Pitch(30),
            tone: Some(4),
            volume: None,
            gate: Some(10),
        },
        "volume row clears only volume"
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.is_dirty());
}

#[test]
fn step_zero_grid_backspace_with_all_timing_inherited_is_a_true_noop() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    app.dirty = false;
    place_cursor(&mut app, 0, 0);

    press(&mut app, KeyCode::Backspace);
    assert_eq!(app.tracker.as_ref().unwrap().cursor_step, 0, "cursor stays");
    assert_eq!(app.undo.len(), 0, "no snapshot");
    assert_eq!(app.redo.len(), 0, "no redo entry");
    assert!(!app.is_dirty(), "no dirty mark");
    assert_eq!(timing(&app, id, 0), (None, None, None));
}

#[test]
fn step_zero_grid_backspace_clears_all_timing_wraps_to_pad_and_undoes() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    set_timing(&mut app, id, 0);
    pattern_mut(&mut app, id).layout = Some(Layout::DRUMS);
    pattern_mut(&mut app, id).steps[0].melody = LaneStep::pitch(30);
    app.dirty = false;
    place_cursor(&mut app, 0, 0);

    press(&mut app, KeyCode::Backspace);
    assert_eq!(timing(&app, id, 0), (None, None, None));
    assert_eq!(
        app.tracker.as_ref().unwrap().cursor_step,
        PATTERN_STEPS,
        "advancing up from step 0 wraps to the pad row"
    );
    assert_eq!(app.undo.len(), 1, "one snapshot");
    assert!(app.is_dirty());
    let pattern = app.song.as_ref().unwrap().pattern(id).unwrap();
    assert_eq!(pattern.layout, Some(Layout::DRUMS), "layout is untouched");
    assert_eq!(pattern.steps[0].melody.note, LaneNote::Pitch(30));

    undo(&mut app);
    assert_eq!(
        timing(&app, id, 0),
        (Some(200), Some(Meter { num: 3, den: 4 }), Some(8)),
        "undo restores the overrides"
    );
    redo(&mut app);
    assert_eq!(timing(&app, id, 0), (None, None, None), "redo re-clears");
}

#[test]
fn step_zero_grid_backspace_with_a_partial_override_still_clears_and_wraps() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    pattern_mut(&mut app, id).steps[0].meter = Some(Meter { num: 3, den: 4 });
    app.dirty = false;
    place_cursor(&mut app, 0, 0);

    press(&mut app, KeyCode::Backspace);
    assert_eq!(timing(&app, id, 0), (None, None, None));
    assert_eq!(app.tracker.as_ref().unwrap().cursor_step, PATTERN_STEPS);
    assert_eq!(app.undo.len(), 1);
    assert!(app.is_dirty());
}

#[test]
fn grid_backspace_timing_clear_above_step_zero_still_advances_up_one_row() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    set_timing(&mut app, id, 2);
    app.dirty = false;
    place_cursor(&mut app, 0, 2);

    press(&mut app, KeyCode::Backspace);
    assert_eq!(timing(&app, id, 2), (None, None, None));
    assert_eq!(app.tracker.as_ref().unwrap().cursor_step, 1);
    assert_eq!(app.undo.len(), 1);
    assert!(app.is_dirty());
}

#[test]
fn step_zero_anchored_range_delete_still_preserves_step_zero_timing() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    set_timing(&mut app, id, 0);
    set_timing(&mut app, id, 1);
    pattern_mut(&mut app, id).steps[0].melody = LaneStep::pitch(30);
    pattern_mut(&mut app, id).steps[1].melody = LaneStep::pitch(31);
    app.dirty = false;
    let tracker = app.tracker.as_mut().unwrap();
    tracker.column = 0;
    tracker.cursor_step = 1;
    tracker.range_anchor = Some((0, 0));

    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        timing(&app, id, 0),
        (Some(200), Some(Meter { num: 3, den: 4 }), Some(8)),
        "range deletion preserves step-0 timing"
    );
    assert_eq!(
        lane(&app, id, 0, Lane::Melody).note,
        LaneNote::Hold,
        "range deletion still clears the lane cells"
    );
    assert_eq!(timing(&app, id, 1), (None, None, None));
    assert_eq!(lane(&app, id, 1, Lane::Melody).note, LaneNote::Hold);
    assert!(app.tracker.as_ref().unwrap().range_anchor.is_none());
}
