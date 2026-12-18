//! Ticket 06: the Tracker's Regeneration overlay and its retained settings.
//! Behavior is asserted through the render/interaction seam and the shared
//! operation results; the retained form stays local to the app.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, generated, open_tracker, press, press_with, select_regen_row};
use crate::model::ids::PatternId;
use crate::model::note::LaneNote;
use crate::model::step::Lane;
use crate::ui::operations::{ConfirmFlags, OperationRequest, execute_from_api};
use crate::ui::regeneration::Row;
use crate::ui::screen::{Screen, Tab};
use crate::ui::song::SongPane;
use crate::ui::test_support::{draw, row_text};

fn ctrl_e(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('e'), KeyModifiers::CONTROL);
}

fn quick_regenerate(app: &mut crate::ui::App, keep_seed: bool) {
    let modifiers = if keep_seed {
        KeyModifiers::CONTROL | KeyModifiers::SHIFT
    } else {
        KeyModifiers::CONTROL
    };
    press_with(app, KeyCode::Char('R'), modifiers);
}

fn tracker_on_generated(app: &mut crate::ui::App) -> PatternId {
    generated(app);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    let id = app.song.as_ref().expect("song").patterns[0].id;
    app.pool_selection = Some(id);
    press(app, KeyCode::Enter);
    assert!(app.tracker.is_some(), "tracker opens from the pool");
    app.undo.clear();
    app.redo.clear();
    id
}

fn frame_lines(app: &mut crate::ui::App) -> Vec<String> {
    let buffer = draw(app, 110, 60);
    (0..60).map(|y| row_text(&buffer, y)).collect()
}

fn seed(app: &crate::ui::App) -> u64 {
    app.song
        .as_ref()
        .expect("song")
        .pattern(app.tracker.as_ref().expect("tracker").pattern_id)
        .expect("pattern")
        .origin
        .as_ref()
        .expect("origin")
        .seed
}

fn melody(app: &crate::ui::App, id: PatternId) -> Vec<LaneNote> {
    (0..16)
        .map(|step| super::lane(app, id, step, Lane::Melody).note)
        .collect()
}

fn type_seed(app: &mut crate::ui::App, digits: &str) {
    select_regen_row(app, Row::Seed);
    for digit in digits.chars() {
        press(app, KeyCode::Char(digit));
    }
}

#[test]
fn ctrl_e_opens_the_tracker_pattern_and_reopen_prefills_the_stored_form() {
    let (_directory, mut app, _log) = app();
    let id = tracker_on_generated(&mut app);
    ctrl_e(&mut app);
    assert!(app.regeneration.is_some(), "Ctrl+E opens the overlay");
    assert_eq!(app.current_screen(), Screen::Regeneration);
    let name = app.song.as_ref().unwrap().pattern(id).unwrap().name.clone();
    assert!(
        frame_lines(&mut app)
            .join("\n")
            .contains(&format!("Regeneration — pattern {id} ({name})")),
        "tracker pattern title"
    );
    {
        let form = &app.regeneration.as_ref().unwrap().form;
        assert!(form.seed_text.is_empty(), "first open is the default form");
        assert!(form.overrides().is_none());
        assert!(form.freeze_tokens().is_empty());
        assert!(!form.keep_seed);
    }

    type_seed(&mut app, "77");
    select_regen_row(&mut app, Row::Density);
    press(&mut app, KeyCode::Right);
    let density = app.regeneration.as_ref().unwrap().form.melo_density;
    assert!(density.is_some(), "density override set");
    select_regen_row(&mut app, Row::FreezeMelody);
    press(&mut app, KeyCode::Enter);

    press(&mut app, KeyCode::Esc);
    assert!(app.regeneration.is_none(), "Esc closes the overlay");
    assert!(app.tracker.is_some(), "tracker stays open");
    let retained = app
        .tracker_regeneration
        .as_ref()
        .expect("Esc stores the tracker form");
    assert_eq!(retained.pattern_id, id);
    assert_eq!(retained.form.seed_text, "77");
    assert_eq!(retained.form.melo_density, density);
    assert!(retained.form.freeze_melody);
    assert!(!retained.form.keep_seed);

    ctrl_e(&mut app);
    let prefilled = &app.regeneration.as_ref().unwrap().form;
    assert_eq!(prefilled.seed_text, "77", "seed prefilled");
    assert_eq!(prefilled.melo_density, density, "override prefilled");
    assert!(prefilled.freeze_melody, "freeze prefilled");
    let rendered = frame_lines(&mut app).join("\n");
    assert!(rendered.contains("77"), "seed rendered: {rendered}");
    assert!(
        rendered.contains("freeze melody") && rendered.contains("[x]"),
        "freeze rendered: {rendered}"
    );
}

#[test]
fn a_song_overlay_starts_fresh_and_never_overwrites_tracker_retained_settings() {
    let (_directory, mut app, _log) = app();
    let id = tracker_on_generated(&mut app);
    ctrl_e(&mut app);
    type_seed(&mut app, "77");
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker_regeneration.is_some());

    // A Song-origin overlay on the same pattern while the Tracker is open
    // starts from the default form and leaves the retained values untouched.
    crate::ui::regeneration::open_pattern(&mut app, id);
    assert!(app.regeneration.is_some());
    assert!(
        app.regeneration.as_ref().unwrap().form.seed_text.is_empty(),
        "Song overlay starts fresh"
    );
    press(&mut app, KeyCode::Esc);
    assert_eq!(
        app.tracker_regeneration.as_ref().unwrap().form.seed_text,
        "77",
        "Song overlay close never writes the tracker's retained form"
    );

    // Closing the tracker clears the retained settings; a later Song overlay
    // still starts fresh and writes nothing.
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker.is_none());
    assert!(app.tracker_regeneration.is_none());
    let _ = id;
}

#[test]
fn the_open_overlay_owns_input_and_makes_tracker_quick_keys_inert() {
    let (_directory, mut app, _log) = app();
    let id = tracker_on_generated(&mut app);
    let song = app.song.clone();
    let undo = app.undo.len();
    ctrl_e(&mut app);
    assert!(app.regeneration.is_some());

    quick_regenerate(&mut app, false);
    quick_regenerate(&mut app, true);
    ctrl_e(&mut app);
    press(&mut app, KeyCode::Char('r'));

    assert!(app.regeneration.is_some(), "overlay stays open");
    assert_eq!(app.current_screen(), Screen::Regeneration);
    assert_eq!(app.song, song, "no tracker shortcut reached the song");
    assert_eq!(app.undo.len(), undo, "no snapshot was taken");
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, id);
    assert!(
        app.tracker_regeneration.is_none(),
        "nothing was stored by the inert keys"
    );
}

#[test]
fn commit_from_the_tracker_keeps_the_overlay_and_feeds_the_warning_lifecycle() {
    let (_directory, mut app, _log) = app();
    let id = tracker_on_generated(&mut app);
    app.latest_generation_warnings = Some(vec!["sentinel".to_owned()]);
    let undo = app.undo.len();
    app.dirty = false;

    ctrl_e(&mut app);
    type_seed(&mut app, "55");
    select_regen_row(&mut app, Row::CommitRegeneration);
    press(&mut app, KeyCode::Enter);

    let state = app.regeneration.as_ref().expect("commit keeps it open");
    let result = state.result.clone().expect("commit result");
    assert!(
        result.header.starts_with("Committed — "),
        "{}",
        result.header
    );
    assert!(state.error.is_none());
    assert!(frame_lines(&mut app).join("\n").contains(&result.header));
    assert_eq!(
        app.song
            .as_ref()
            .unwrap()
            .pattern(id)
            .unwrap()
            .origin
            .as_ref()
            .unwrap()
            .seed,
        55
    );
    assert_eq!(app.undo.len(), undo + 1, "one snapshot");
    assert!(app.is_dirty());
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, id);
    assert_eq!(
        app.latest_generation_warnings.as_deref(),
        Some(result.candidate.warnings.as_slice()),
        "the shared recording point receives the committed candidate warnings"
    );

    press(&mut app, KeyCode::Esc);
    let retained = app.tracker_regeneration.as_ref().expect("stored");
    assert_eq!(retained.pattern_id, id);
    assert_eq!(retained.form.seed_text, "55");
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

    press(&mut app, KeyCode::Char('c'));
    assert!(app.tracker_regeneration.is_some(), "edit keeps retained");

    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, id);
    assert!(
        app.tracker_regeneration.is_some(),
        "undo on the same pattern keeps retained"
    );
}

#[test]
fn blank_retained_seed_keeps_the_quick_shortcut_keep_seed_meaning() {
    let (_directory, mut app, _log) = app();
    let id = tracker_on_generated(&mut app);
    ctrl_e(&mut app);
    press(&mut app, KeyCode::Esc);
    let first = seed(&app);

    quick_regenerate(&mut app, false);
    let next = seed(&app);
    assert_ne!(next, first, "Ctrl+R draws the next seed");
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, id);

    quick_regenerate(&mut app, true);
    assert_eq!(seed(&app), next, "Ctrl+Shift+R keeps the current seed");
    assert_eq!(
        app.tracker_regeneration.as_ref().unwrap().form.seed_text,
        "",
        "the blank seed is retained"
    );
}

#[test]
fn explicit_retained_seed_is_sent_by_both_quick_shortcuts_with_overrides_and_freeze() {
    let (_directory, mut app, _log) = app();
    let id = tracker_on_generated(&mut app);
    let melody_before = melody(&app, id);
    ctrl_e(&mut app);
    type_seed(&mut app, "12345");
    select_regen_row(&mut app, Row::Density);
    press(&mut app, KeyCode::Right);
    let density = app.regeneration.as_ref().unwrap().form.melo_density;
    select_regen_row(&mut app, Row::FreezeMelody);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Esc);

    quick_regenerate(&mut app, true);
    assert_eq!(seed(&app), 12345, "explicit seed overrides keep-current");
    let pattern = app.song.as_ref().unwrap().pattern(id).unwrap();
    assert_eq!(
        pattern.origin.as_ref().unwrap().params.melo_density,
        density.expect("density override set")
    );
    assert_eq!(melody(&app, id), melody_before, "freeze melody kept it");

    quick_regenerate(&mut app, false);
    assert_eq!(seed(&app), 12345, "both shortcuts send the explicit seed");
    assert_eq!(
        app.tracker_regeneration.as_ref().unwrap().form.seed_text,
        "12345"
    );
}

#[test]
fn closing_moved_off_the_original_pattern_discards_the_form_instead_of_writing_it() {
    let (_directory, mut app, _log) = app();
    let id = tracker_on_generated(&mut app);
    let other = app.song.as_ref().unwrap().patterns[1].id;
    ctrl_e(&mut app);
    type_seed(&mut app, "99");
    // Simulate an undo/clamp that moved the Tracker off the overlay's
    // original pattern while the overlay stayed open.
    app.tracker.as_mut().unwrap().pattern_id = other;
    press(&mut app, KeyCode::Esc);
    assert!(app.regeneration.is_none());
    assert!(
        app.tracker_regeneration.is_none(),
        "values are discarded, never written to the new pattern {other}"
    );
    let _ = id;
}

#[test]
fn an_undo_clamp_to_another_pattern_drops_the_retained_form() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    let original = app.song.as_ref().unwrap().patterns[0].id;
    app.pool_selection = Some(original);
    press(&mut app, KeyCode::Char('c'));
    let copy = app.pool_selection.expect("copy is selected");
    assert_ne!(copy, original);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, copy);
    ctrl_e(&mut app);
    type_seed(&mut app, "99");
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.tracker_regeneration.as_ref().unwrap().pattern_id, copy);

    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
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
