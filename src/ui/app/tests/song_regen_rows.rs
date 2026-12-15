//! Seam 18: the Song page's `b`/`d` regen-row toggles for generated pool patterns.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, generated, open_pattern_target, press, press_with, walked_help_rows};
use crate::model::ids::PatternId;
use crate::model::song::RowChoice;
use crate::model::step::Step;
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;

fn rows(app: &crate::ui::App, id: PatternId) -> (RowChoice, RowChoice) {
    let origin = app
        .song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .origin
        .as_ref()
        .expect("generated origin");
    (origin.bass_row, origin.drums_row)
}

fn steps(app: &crate::ui::App, id: PatternId) -> Vec<Step> {
    app.song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .steps
        .clone()
}

fn set_rows(app: &mut crate::ui::App, id: PatternId, bass: RowChoice, drums: RowChoice) {
    let origin = app
        .song
        .as_mut()
        .unwrap()
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .unwrap()
        .origin
        .as_mut()
        .expect("generated origin");
    origin.bass_row = bass;
    origin.drums_row = drums;
}

/// A generated song on the Song page with that song's first pool pattern selected.
fn generated_pattern(app: &mut crate::ui::App) -> PatternId {
    generated(app);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.selected_pool().expect("a generated pool pattern")
}

/// Drop the dirty flag and undo/redo history the setup itself produced.
fn clean_baseline(app: &mut crate::ui::App) {
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
}

#[test]
fn b_and_shift_b_toggle_the_bass_regen_row_only() {
    let (_directory, mut app, _log) = app();
    let id = generated_pattern(&mut app);
    set_rows(&mut app, id, RowChoice::Basic, RowChoice::Final);
    let steps_before = steps(&app, id);
    clean_baseline(&mut app);
    app.set_status("keep me");

    press(&mut app, KeyCode::Char('b'));
    assert_eq!(rows(&app, id), (RowChoice::Final, RowChoice::Final));
    assert_eq!(steps(&app, id), steps_before, "steps are untouched");
    assert_eq!(app.undo.len(), 1, "exactly one snapshot");
    assert!(app.is_dirty());
    assert_eq!(
        app.status_message(),
        Some("bass regen row final - regenerate to apply")
    );

    press_with(&mut app, KeyCode::Char('B'), KeyModifiers::SHIFT);
    assert_eq!(
        rows(&app, id),
        (RowChoice::Basic, RowChoice::Final),
        "the drums choice is untouched"
    );
    assert_eq!(steps(&app, id), steps_before, "steps are untouched");
    assert_eq!(app.undo.len(), 2);
    assert!(app.is_dirty());
    assert_eq!(
        app.status_message(),
        Some("bass regen row basic - regenerate to apply")
    );
}

#[test]
fn d_and_shift_d_toggle_the_drums_regen_row_only() {
    let (_directory, mut app, _log) = app();
    let id = generated_pattern(&mut app);
    set_rows(&mut app, id, RowChoice::Final, RowChoice::Basic);
    let steps_before = steps(&app, id);
    clean_baseline(&mut app);

    press(&mut app, KeyCode::Char('d'));
    assert_eq!(rows(&app, id), (RowChoice::Final, RowChoice::Final));
    assert_eq!(steps(&app, id), steps_before, "steps are untouched");
    assert_eq!(app.undo.len(), 1, "exactly one snapshot");
    assert!(app.is_dirty());
    assert_eq!(
        app.status_message(),
        Some("drums regen row final - regenerate to apply")
    );

    press_with(&mut app, KeyCode::Char('D'), KeyModifiers::SHIFT);
    assert_eq!(
        rows(&app, id),
        (RowChoice::Final, RowChoice::Basic),
        "the bass choice is untouched"
    );
    assert_eq!(steps(&app, id), steps_before, "steps are untouched");

    // An uppercase `D` toggles even when the terminal reports no SHIFT.
    press(&mut app, KeyCode::Char('D'));
    assert_eq!(rows(&app, id), (RowChoice::Final, RowChoice::Final));
    assert_eq!(steps(&app, id), steps_before, "steps are untouched");
    assert_eq!(app.undo.len(), 3);
    assert_eq!(
        app.status_message(),
        Some("drums regen row final - regenerate to apply")
    );
}

#[test]
fn ctrl_and_alt_b_and_d_do_not_toggle_from_the_pool() {
    let (_directory, mut app, _log) = app();
    let id = generated_pattern(&mut app);
    set_rows(&mut app, id, RowChoice::Basic, RowChoice::Basic);
    let steps_before = steps(&app, id);
    clean_baseline(&mut app);
    app.set_status("keep me");

    for code in [
        KeyCode::Char('b'),
        KeyCode::Char('B'),
        KeyCode::Char('d'),
        KeyCode::Char('D'),
    ] {
        press_with(&mut app, code, KeyModifiers::CONTROL);
        press_with(&mut app, code, KeyModifiers::ALT);
    }

    assert_eq!(rows(&app, id), (RowChoice::Basic, RowChoice::Basic));
    assert_eq!(steps(&app, id), steps_before);
    assert!(app.undo.is_empty(), "no snapshot pushed");
    assert!(!app.is_dirty());
    assert_eq!(app.status_message(), Some("keep me"));
}

#[test]
fn one_undo_restores_the_previous_choice() {
    let (_directory, mut app, _log) = app();
    let id = generated_pattern(&mut app);
    set_rows(&mut app, id, RowChoice::Basic, RowChoice::Basic);
    let steps_before = steps(&app, id);
    clean_baseline(&mut app);

    press(&mut app, KeyCode::Char('d'));
    assert_eq!(rows(&app, id), (RowChoice::Basic, RowChoice::Final));
    assert_eq!(app.undo.len(), 1);

    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(rows(&app, id), (RowChoice::Basic, RowChoice::Basic));
    assert_eq!(steps(&app, id), steps_before);
    assert!(app.undo.is_empty());
}

#[test]
fn d_duplicates_only_with_arrangement_focus_and_b_is_inert_there() {
    let (_directory, mut app, _log) = app();
    let id = generated_pattern(&mut app);
    set_rows(&mut app, id, RowChoice::Basic, RowChoice::Basic);
    {
        let song = app.song.as_mut().unwrap();
        song.arrangement = vec![id];
        song.playback.play_start = 0;
        song.playback.play_end = 0;
    }
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = 0;
    clean_baseline(&mut app);
    app.set_status("keep me");

    press(&mut app, KeyCode::Char('b'));
    press_with(&mut app, KeyCode::Char('d'), KeyModifiers::CONTROL);
    press_with(&mut app, KeyCode::Char('d'), KeyModifiers::ALT);
    assert_eq!(rows(&app, id), (RowChoice::Basic, RowChoice::Basic));
    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![id]);
    assert!(app.undo.is_empty(), "no snapshot pushed");
    assert!(!app.is_dirty());
    assert_eq!(app.status_message(), Some("keep me"));

    press(&mut app, KeyCode::Char('d'));
    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![id, id]);
    assert_eq!(
        rows(&app, id),
        (RowChoice::Basic, RowChoice::Basic),
        "arrangement `d` duplicates instead of toggling"
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.is_dirty());

    press_with(&mut app, KeyCode::Char('D'), KeyModifiers::SHIFT);
    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![id, id, id]);
    assert_eq!(rows(&app, id), (RowChoice::Basic, RowChoice::Basic));
}

#[test]
fn hand_made_patterns_ignore_both_toggle_keys() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().unwrap();
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    let steps_before = steps(&app, id);
    clean_baseline(&mut app);
    app.set_status("keep me");

    press(&mut app, KeyCode::Char('b'));
    press_with(&mut app, KeyCode::Char('B'), KeyModifiers::SHIFT);
    press(&mut app, KeyCode::Char('d'));
    press_with(&mut app, KeyCode::Char('D'), KeyModifiers::SHIFT);

    let song = app.song.as_ref().unwrap();
    assert!(
        song.pattern(id).unwrap().origin.is_none(),
        "still hand-made, no origin invented"
    );
    assert_eq!(steps(&app, id), steps_before);
    assert!(app.undo.is_empty(), "no snapshot pushed");
    assert!(!app.is_dirty());
    assert_eq!(app.status_message(), Some("keep me"));
}

#[test]
fn a_pattern_id_shared_by_two_slots_observes_the_same_regenerated_steps() {
    let (_directory, mut app, _log) = app();
    let id = generated_pattern(&mut app);
    set_rows(&mut app, id, RowChoice::Basic, RowChoice::Basic);
    {
        let song = app.song.as_mut().unwrap();
        song.arrangement = vec![id, id];
        song.playback.play_start = 0;
        song.playback.play_end = 1;
    }
    app.pool_selection = Some(id);
    clean_baseline(&mut app);

    press(&mut app, KeyCode::Char('b'));
    let slot_ids = app.song.as_ref().unwrap().arrangement.clone();
    assert_eq!(slot_ids, vec![id, id]);
    for slot in &slot_ids {
        assert_eq!(rows(&app, *slot), (RowChoice::Final, RowChoice::Basic));
    }

    // Regenerate (same seed) through the generator overlay, as a user would.
    open_pattern_target(&mut app);
    press_with(
        &mut app,
        KeyCode::Char('r'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    press(&mut app, KeyCode::Esc);
    assert!(app.generator.is_none(), "the overlay closes");

    let song = app.song.as_ref().unwrap();
    assert_eq!(song.arrangement, vec![id, id], "both slots keep the id");
    let first = song.pattern(song.arrangement[0]).unwrap();
    let second = song.pattern(song.arrangement[1]).unwrap();
    assert_eq!(
        first.steps, second.steps,
        "both slots observe the same regenerated steps"
    );
    let origin = first.origin.as_ref().unwrap();
    assert_eq!(
        (origin.bass_row, origin.drums_row),
        (RowChoice::Final, RowChoice::Basic),
        "the toggled choice survives regeneration into both slots"
    );
}

#[test]
fn a_copied_pattern_inherits_both_rows_and_toggles_independently() {
    let (_directory, mut app, _log) = app();
    let id = generated_pattern(&mut app);
    set_rows(&mut app, id, RowChoice::Final, RowChoice::Basic);
    clean_baseline(&mut app);

    press(&mut app, KeyCode::Char('c'));
    let copy_id = app.selected_pool().expect("the copy is selected");
    assert_ne!(copy_id, id);
    assert_eq!(rows(&app, copy_id), (RowChoice::Final, RowChoice::Basic));
    assert_eq!(rows(&app, id), (RowChoice::Final, RowChoice::Basic));
    let copy_steps = steps(&app, copy_id);
    assert_eq!(copy_steps, steps(&app, id), "the copy starts identical");

    press(&mut app, KeyCode::Char('b'));
    assert_eq!(rows(&app, copy_id), (RowChoice::Basic, RowChoice::Basic));
    assert_eq!(
        rows(&app, id),
        (RowChoice::Final, RowChoice::Basic),
        "the source keeps its bass choice"
    );

    press(&mut app, KeyCode::Char('d'));
    assert_eq!(rows(&app, copy_id), (RowChoice::Basic, RowChoice::Final));
    assert_eq!(
        rows(&app, id),
        (RowChoice::Final, RowChoice::Basic),
        "the source keeps its drums choice"
    );
    assert_eq!(steps(&app, copy_id), copy_steps, "steps are untouched");
}

#[test]
fn the_help_overlay_lists_the_regen_row_toggles_and_popup_marker() {
    let (_directory, mut app, _log) = app();
    app.help_open = true;

    let rows = walked_help_rows(&mut app, 100, 30);
    let page = rows.join("\n");

    assert!(
        rows.iter()
            .any(|row| row.contains("toggle the bass regen row")),
        "Song-page b line listed: {page}"
    );
    assert!(
        rows.iter()
            .any(|row| row.contains("toggle the drums regen row")),
        "Song-page d line listed: {page}"
    );
    assert!(
        rows.iter()
            .any(|row| row.contains("regen row") && row.contains("bass/drums")),
        "pattern-info regen row line listed: {page}"
    );
}
