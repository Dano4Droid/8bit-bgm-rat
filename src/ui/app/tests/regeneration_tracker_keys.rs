//! Tracker quick regeneration key contract: plain `Ctrl+R` applies the
//! retained Regeneration form verbatim, `Ctrl+Shift+R` encodings are ignored,
//! and a missing retained form keeps the plain next-seed behavior.

use ratatui::crossterm::event::KeyCode;

use super::regeneration_tracker::{
    ctrl_e, ctrl_shift_regenerate_encodings, frame_lines, melody, quick_regenerate, seed,
    tracker_on_generated, type_seed,
};
use super::{app, press, press_with, select_regen_row};
use crate::ui::generator::DENSITIES;
use crate::ui::regeneration::Row;

#[test]
fn blank_retained_seed_uses_the_retained_keep_seed_toggle() {
    let (_directory, mut app, _log) = app();
    let id = tracker_on_generated(&mut app);
    let first = seed(&app);
    ctrl_e(&mut app);
    // A preview is an overlay action only; it changes nothing and quick
    // regeneration still commits afterwards.
    select_regen_row(&mut app, Row::PreviewCandidate);
    press(&mut app, KeyCode::Enter);
    let rendered = frame_lines(&mut app).join("\n");
    assert!(
        rendered.contains("Preview — seed"),
        "preview rendered: {rendered}"
    );
    assert_eq!(seed(&app), first, "preview takes no document change");
    press(&mut app, KeyCode::Esc);

    let undo = app.undo.len();
    quick_regenerate(&mut app);
    let next = seed(&app);
    assert_eq!(
        next,
        first.wrapping_add(1),
        "Ctrl+R draws the next seed when the retained keep seed is off"
    );
    assert_eq!(app.undo.len(), undo + 1, "one snapshot");
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, id);
    ctrl_e(&mut app);
    let rendered = frame_lines(&mut app).join("\n");
    assert!(
        rendered.contains("(blank)"),
        "the blank seed stays retained: {rendered}"
    );

    select_regen_row(&mut app, Row::KeepSeed);
    press(&mut app, KeyCode::Enter);
    let rendered = frame_lines(&mut app).join("\n");
    assert!(
        rendered.contains("keep seed") && rendered.contains("on"),
        "keep seed toggle visibly on: {rendered}"
    );
    press(&mut app, KeyCode::Esc);

    let undo = app.undo.len();
    quick_regenerate(&mut app);
    assert_eq!(
        seed(&app),
        next,
        "Ctrl+R keeps the stored seed when the retained keep seed is on"
    );
    assert_eq!(app.undo.len(), undo + 1, "one snapshot");
    ctrl_e(&mut app);
    let rendered = frame_lines(&mut app).join("\n");
    assert!(
        rendered.contains("(blank)") && rendered.contains("keep seed") && rendered.contains("on"),
        "the blank seed and keep seed survive quick regeneration: {rendered}"
    );
    press(&mut app, KeyCode::Esc);
}

#[test]
fn no_retained_form_plain_ctrl_r_uses_next_seed_without_overrides_or_freeze() {
    let (_directory, mut app, _log) = app();
    let id = tracker_on_generated(&mut app);
    let before = app.song.as_ref().unwrap().pattern(id).unwrap().clone();
    let melody_before = melody(&app, id);
    let undo = app.undo.len();

    quick_regenerate(&mut app);

    let after = app.song.as_ref().unwrap().pattern(id).unwrap();
    let origin = after.origin.as_ref().unwrap();
    let before_origin = before.origin.as_ref().unwrap();
    assert_eq!(
        origin.seed,
        before_origin.seed.wrapping_add(1),
        "no retained form draws the next seed"
    );
    assert_eq!(
        origin.params, before_origin.params,
        "no retained form applies no overrides"
    );
    assert_eq!(origin.bass_row, before_origin.bass_row);
    assert_eq!(origin.drums_row, before_origin.drums_row);
    assert_ne!(
        melody(&app, id),
        melody_before,
        "no retained form applies no freeze"
    );
    assert_eq!(app.undo.len(), undo + 1, "one snapshot");
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, id);
}

#[test]
fn explicit_retained_seed_is_sent_verbatim_with_overrides_and_freeze() {
    let (_directory, mut app, _log) = app();
    let id = tracker_on_generated(&mut app);
    let melody_before = melody(&app, id);
    ctrl_e(&mut app);
    type_seed(&mut app, "12345");
    let before_density = app
        .song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .origin
        .as_ref()
        .unwrap()
        .params
        .melo_density;
    select_regen_row(&mut app, Row::Density);
    press(&mut app, KeyCode::Right);
    select_regen_row(&mut app, Row::FreezeMelody);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Esc);
    let undo = app.undo.len();

    quick_regenerate(&mut app);
    assert_eq!(
        seed(&app),
        12345,
        "explicit retained seed is sent verbatim with keep_seed false"
    );
    let pattern = app.song.as_ref().unwrap().pattern(id).unwrap();
    assert_eq!(
        pattern.origin.as_ref().unwrap().params.melo_density,
        DENSITIES[0],
        "retained density override applied"
    );
    assert_ne!(
        before_density, DENSITIES[0],
        "the override differs from the baseline"
    );
    assert_eq!(melody(&app, id), melody_before, "freeze melody kept it");
    assert_eq!(app.undo.len(), undo + 1, "one snapshot");
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, id);

    quick_regenerate(&mut app);
    assert_eq!(seed(&app), 12345, "plain Ctrl+R replays the explicit seed");
    assert_eq!(melody(&app, id), melody_before, "freeze still applies");
    assert_eq!(
        app.undo.len(),
        undo + 2,
        "each quick regeneration snapshots"
    );
    ctrl_e(&mut app);
    let rendered = frame_lines(&mut app).join("\n");
    assert!(
        rendered.contains("12345") && rendered.contains("(seed set)"),
        "the explicit seed stays prefilled: {rendered}"
    );
    press(&mut app, KeyCode::Esc);
}

#[test]
fn ctrl_shift_r_encodings_are_ignored_in_the_tracker_without_action_or_status() {
    let (_directory, mut app, _log) = app();
    let id = tracker_on_generated(&mut app);
    ctrl_e(&mut app);
    type_seed(&mut app, "777");
    select_regen_row(&mut app, Row::Density);
    press(&mut app, KeyCode::Right);
    select_regen_row(&mut app, Row::FreezeMelody);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Esc);

    let song_before = app.song.clone();
    let undo = app.undo.len();
    app.dirty = false;
    app.set_status("keep me");
    let frame_before = frame_lines(&mut app);
    for (code, modifiers) in ctrl_shift_regenerate_encodings() {
        press_with(&mut app, code, modifiers);
        assert_eq!(
            app.song, song_before,
            "no regeneration for {code:?} {modifiers:?}"
        );
        assert_eq!(
            app.undo.len(),
            undo,
            "no snapshot for {code:?} {modifiers:?}"
        );
        assert_eq!(
            app.status_message(),
            Some("keep me"),
            "no status for {code:?} {modifiers:?}"
        );
        assert_eq!(
            frame_lines(&mut app),
            frame_before,
            "frame unchanged for {code:?} {modifiers:?}"
        );
    }
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, id);
    assert!(!app.is_dirty(), "ignored keys leave the dirty flag alone");
}
