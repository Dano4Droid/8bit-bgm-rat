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
    app.mark_edited();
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
    app.mark_edited();
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = 0;
    clean_baseline(&mut app);
    app.set_status("keep me");

    let pool_len = app.song.as_ref().unwrap().patterns.len();
    press(&mut app, KeyCode::Char('b'));
    press_with(&mut app, KeyCode::Char('d'), KeyModifiers::CONTROL);
    press_with(&mut app, KeyCode::Char('d'), KeyModifiers::ALT);
    press_with(&mut app, KeyCode::Char('D'), KeyModifiers::CONTROL);
    press_with(&mut app, KeyCode::Char('D'), KeyModifiers::ALT);
    assert_eq!(rows(&app, id), (RowChoice::Basic, RowChoice::Basic));
    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![id]);
    assert_eq!(app.song.as_ref().unwrap().patterns.len(), pool_len);
    assert!(app.undo.is_empty(), "no snapshot pushed");
    assert!(!app.is_dirty());
    assert_eq!(app.status_message(), Some("keep me"));

    press(&mut app, KeyCode::Char('d'));
    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![id, id]);
    assert_eq!(
        app.song.as_ref().unwrap().patterns.len(),
        pool_len,
        "plain `d` adds a reference, not a pool pattern"
    );
    assert_eq!(app.arrangement_selection, 1);
    assert_eq!(app.pool_selection, Some(id));
    assert_eq!(
        rows(&app, id),
        (RowChoice::Basic, RowChoice::Basic),
        "arrangement `d` duplicates instead of toggling"
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.is_dirty());

    let source = app.song.as_ref().unwrap().pattern(id).unwrap().clone();
    let new_id = app
        .song
        .as_ref()
        .unwrap()
        .patterns
        .iter()
        .map(|pattern| pattern.id)
        .max()
        .unwrap()
        + 1;
    press_with(&mut app, KeyCode::Char('D'), KeyModifiers::SHIFT);
    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![id, id, new_id]);
    assert_eq!(app.song.as_ref().unwrap().patterns.len(), pool_len + 1);
    let mut expected = source.clone();
    expected.id = new_id;
    expected.name = format!("{}*", source.name);
    assert_eq!(
        app.song.as_ref().unwrap().pattern(new_id),
        Some(&expected),
        "Shift+D clones every field but id and name"
    );
    assert_eq!(
        app.song.as_ref().unwrap().pattern(id),
        Some(&source),
        "the original pattern is untouched"
    );
    assert_eq!(rows(&app, id), (RowChoice::Basic, RowChoice::Basic));
    assert_eq!(app.arrangement_selection, 2);
    assert_eq!(app.pool_selection, Some(new_id));
    assert_eq!(app.selected_pool(), Some(new_id));
    assert_eq!(app.undo.len(), 2, "one snapshot per duplicate");
    assert!(app.is_dirty());
}

#[test]
fn shift_d_variants_clone_the_focused_slot_pattern_into_the_pool() {
    let (_directory, mut app, _log) = app();
    let id = generated_pattern(&mut app);
    let other = app
        .song
        .as_ref()
        .unwrap()
        .patterns
        .iter()
        .find(|pattern| pattern.id != id)
        .unwrap()
        .id;
    {
        let song = app.song.as_mut().unwrap();
        song.arrangement = vec![other, id, other];
        song.playback.play_start = 0;
        song.playback.play_end = 2;
    }
    app.mark_edited();
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = 1;
    clean_baseline(&mut app);
    let source = app.song.as_ref().unwrap().pattern(id).unwrap().clone();
    let other_source = app.song.as_ref().unwrap().pattern(other).unwrap().clone();
    let pool_len = app.song.as_ref().unwrap().patterns.len();
    let first_new = app
        .song
        .as_ref()
        .unwrap()
        .patterns
        .iter()
        .map(|pattern| pattern.id)
        .max()
        .unwrap()
        + 1;

    // An uppercase `D` clones even when the terminal reports no SHIFT.
    press(&mut app, KeyCode::Char('D'));
    let mut expected = source.clone();
    expected.id = first_new;
    expected.name = format!("{}*", source.name);
    assert_eq!(
        app.song.as_ref().unwrap().pattern(first_new),
        Some(&expected)
    );
    assert_eq!(app.song.as_ref().unwrap().pattern(id), Some(&source));
    assert_eq!(
        app.song.as_ref().unwrap().pattern(other),
        Some(&other_source)
    );
    assert_eq!(
        app.song.as_ref().unwrap().arrangement,
        vec![other, id, first_new, other]
    );
    assert_eq!(app.song.as_ref().unwrap().patterns.len(), pool_len + 1);
    assert_eq!(app.arrangement_selection, 2);
    assert_eq!(app.pool_selection, Some(first_new));
    assert_eq!(app.selected_pool(), Some(first_new));
    assert_eq!(
        app.song.as_ref().unwrap().playback.play_end,
        3,
        "the play range grows over the inserted slot"
    );
    assert_eq!(app.undo.len(), 1, "exactly one snapshot");
    assert!(app.is_dirty());

    // A lowercase `d` carrying SHIFT clones the focused (new) slot again.
    press_with(&mut app, KeyCode::Char('d'), KeyModifiers::SHIFT);
    let second_new = first_new + 1;
    let mut expected = expected;
    expected.id = second_new;
    expected.name = format!("{}*", expected.name);
    assert_eq!(
        app.song.as_ref().unwrap().pattern(second_new),
        Some(&expected),
        "the second clone carries the second `*`"
    );
    assert_eq!(
        app.song.as_ref().unwrap().arrangement,
        vec![other, id, first_new, second_new, other]
    );
    assert_eq!(app.arrangement_selection, 3);
    assert_eq!(app.pool_selection, Some(second_new));
    assert_eq!(app.song.as_ref().unwrap().playback.play_end, 4);
    assert_eq!(app.undo.len(), 2);
    assert!(app.is_dirty());
}

#[test]
fn one_undo_after_shift_d_restores_pool_arrangement_and_range() {
    let (_directory, mut app, _log) = app();
    let id = generated_pattern(&mut app);
    {
        let song = app.song.as_mut().unwrap();
        song.arrangement = vec![id];
        song.playback.play_start = 0;
        song.playback.play_end = 0;
    }
    app.mark_edited();
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = 0;
    clean_baseline(&mut app);
    let before = app.song.clone();
    let pool_len = app.song.as_ref().unwrap().patterns.len();

    press_with(&mut app, KeyCode::Char('D'), KeyModifiers::SHIFT);
    assert_eq!(app.song.as_ref().unwrap().arrangement.len(), 2);
    assert_eq!(app.song.as_ref().unwrap().patterns.len(), pool_len + 1);
    assert_eq!(app.song.as_ref().unwrap().playback.play_end, 1);
    assert_eq!(app.undo.len(), 1);

    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(
        app.song, before,
        "pool, arrangement and play range are restored"
    );
    assert_eq!(app.selected_pool(), Some(id));
    assert!(app.undo.is_empty());
}

#[test]
fn shift_d_without_a_pool_source_is_a_noop() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().unwrap();
    app.tab = Tab::Song;
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = 0;
    clean_baseline(&mut app);
    app.set_status("keep me");

    // Empty arrangement: nothing focused, nothing copied.
    press(&mut app, KeyCode::Char('D'));
    press_with(&mut app, KeyCode::Char('d'), KeyModifiers::SHIFT);
    press(&mut app, KeyCode::Char('d'));
    assert_eq!(app.song.as_ref().unwrap().patterns.len(), 1);
    assert!(app.song.as_ref().unwrap().arrangement.is_empty());
    assert!(app.undo.is_empty(), "no snapshot pushed");
    assert!(!app.is_dirty());
    assert_eq!(app.status_message(), Some("keep me"));
    assert_eq!(app.pool_selection, Some(id));

    // Focused slot referencing a pattern missing from the pool: no half-copy.
    let missing = id + 1000;
    app.song.as_mut().unwrap().arrangement = vec![missing];
    app.mark_edited();
    app.dirty = false;
    app.set_status("keep me");
    press(&mut app, KeyCode::Char('D'));
    press_with(&mut app, KeyCode::Char('d'), KeyModifiers::SHIFT);
    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![missing]);
    assert_eq!(app.song.as_ref().unwrap().patterns.len(), 1);
    assert_eq!(app.song.as_ref().unwrap().pattern(id).unwrap().id, id);
    assert!(app.undo.is_empty(), "no snapshot pushed");
    assert!(!app.is_dirty());
    assert_eq!(app.status_message(), Some("keep me"));
    assert_eq!(app.pool_selection, Some(id));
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
    app.mark_edited();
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
            .any(|row| { row.contains("duplicate the focused arrangement slot (reference)") }),
        "arrangement plain-d line listed: {page}"
    );
    assert!(
        rows.iter().any(|row| {
            row.contains("duplicate the focused arrangement slot as a new pool pattern")
        }),
        "arrangement Shift+D line listed: {page}"
    );
    assert!(
        rows.iter()
            .any(|row| row.contains("regen row") && row.contains("bass/drums")),
        "pattern-info regen row line listed: {page}"
    );
}
