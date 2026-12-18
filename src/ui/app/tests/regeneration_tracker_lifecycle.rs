//! Ticket 06 retained-settings lifecycle: survival on the same pattern,
//! stale exact-id discard, and every clearing hook.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::regeneration_tracker::{ctrl_e, quick_regenerate, tracker_on_generated, type_seed};
use super::{app, generated, open_tracker, press, press_with, select_regen_row};
use crate::model::ids::PatternId;
use crate::ui::operations::{ConfirmFlags, OperationRequest, execute_from_api};
use crate::ui::regeneration::Row;
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;

/// Open the Tracker on a freshly copied pattern so one undo removes it and
/// clamps the Tracker onto another pattern id.
fn tracker_on_copy(app: &mut crate::ui::App) -> PatternId {
    generated(app);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    let original = app.song.as_ref().expect("song").patterns[0].id;
    app.pool_selection = Some(original);
    press(app, KeyCode::Char('c'));
    let copy = app.pool_selection.expect("copy is selected");
    assert_ne!(copy, original);
    press(app, KeyCode::Enter);
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, copy);
    copy
}

fn undo(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('z'), KeyModifiers::CONTROL);
}

#[test]
fn retained_form_survives_quick_regenerations_edits_and_undo_on_the_same_pattern() {
    let (_directory, mut app, _log) = app();
    let id = tracker_on_generated(&mut app);
    ctrl_e(&mut app);
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker_regeneration.is_some(), "defaults are retained");

    quick_regenerate(&mut app, false);
    quick_regenerate(&mut app, true);
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, id);
    let retained = app
        .tracker_regeneration
        .as_ref()
        .expect("quick regeneration keeps the retained form");
    assert_eq!(retained.pattern_id, id);

    let steps_before = app
        .song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .steps
        .clone();
    press(&mut app, KeyCode::Char('c'));
    assert_ne!(
        app.song.as_ref().unwrap().pattern(id).unwrap().steps,
        steps_before,
        "the edit changed the pattern"
    );
    assert!(app.tracker_regeneration.is_some(), "edit keeps retained");

    undo(&mut app);
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, id);
    assert!(
        app.tracker_regeneration.is_some(),
        "undo on the same pattern keeps retained"
    );
}

#[test]
fn an_undo_removing_the_pattern_makes_close_discard_the_form_instead_of_writing_it() {
    let (_directory, mut app, _log) = app();
    let copy = tracker_on_copy(&mut app);
    ctrl_e(&mut app);
    type_seed(&mut app, "99");
    undo(&mut app);
    let clamped = app.tracker.as_ref().unwrap().pattern_id;
    assert_ne!(clamped, copy, "undo removed the copy and clamped");

    assert!(app.regeneration.is_some(), "undo leaves the overlay open");
    press(&mut app, KeyCode::Esc);
    assert!(app.regeneration.is_none());
    assert!(
        app.tracker_regeneration.is_none(),
        "values are discarded, never written to the new pattern {clamped}"
    );
}

#[test]
fn an_undo_clamp_to_another_pattern_drops_the_retained_form() {
    let (_directory, mut app, _log) = app();
    let copy = tracker_on_copy(&mut app);
    ctrl_e(&mut app);
    type_seed(&mut app, "99");
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.tracker_regeneration.as_ref().unwrap().pattern_id, copy);

    undo(&mut app);
    assert_ne!(
        app.tracker.as_ref().unwrap().pattern_id,
        copy,
        "undo removed the copy and clamped the tracker"
    );
    assert!(
        app.tracker_regeneration.is_none(),
        "settings for the removed pattern are dropped"
    );
}

#[test]
fn retained_settings_clear_on_tracker_close_another_pattern_and_song_replacement() {
    let (_directory, mut app, _log) = app();
    let id = tracker_on_generated(&mut app);
    ctrl_e(&mut app);
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker_regeneration.is_some());

    press(&mut app, KeyCode::Esc);
    assert!(app.tracker.is_none());
    assert!(app.tracker_regeneration.is_none(), "tracker close clears");

    // Opening another pattern clears whatever the previous one stored.
    let other = app.song.as_ref().unwrap().patterns[1].id;
    app.pool_selection = Some(id);
    press(&mut app, KeyCode::Enter);
    ctrl_e(&mut app);
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker_regeneration.is_some());
    press(&mut app, KeyCode::Esc);
    app.pool_selection = Some(other);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, other);
    assert!(app.tracker_regeneration.is_none(), "another pattern clears");

    // UI song replacement.
    ctrl_e(&mut app);
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker_regeneration.is_some());
    app.new_song();
    assert!(app.tracker_regeneration.is_none(), "UI replacement clears");

    // API document replacement.
    let _id = open_tracker(&mut app);
    ctrl_e(&mut app);
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker_regeneration.is_some());
    execute_from_api(
        &mut app,
        OperationRequest::NewSong {
            flags: ConfirmFlags {
                discard: true,
                ..ConfirmFlags::none()
            },
        },
    )
    .expect("api new song");
    assert!(app.tracker_regeneration.is_none(), "API replacement clears");
}

#[test]
fn the_retained_quick_keys_leave_no_warning_or_preview_mode_behind() {
    let (_directory, mut app, _log) = app();
    tracker_on_generated(&mut app);
    ctrl_e(&mut app);
    select_regen_row(&mut app, Row::PreviewCandidate);
    press(&mut app, KeyCode::Enter);
    assert!(app.regeneration.as_ref().unwrap().result.is_some());
    press(&mut app, KeyCode::Esc);
    assert!(
        app.regeneration.is_none(),
        "closing clears the preview result; preview is not retained as a quick mode"
    );
    assert!(
        app.tracker_regeneration
            .as_ref()
            .is_some_and(|retained| retained.form == Default::default())
    );
}
