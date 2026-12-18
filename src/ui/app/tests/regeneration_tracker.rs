//! Ticket 06: the Tracker's Regeneration overlay — opening/prefill, input
//! ownership, commit/warning lifecycle and quick-key seed/keep-seed
//! semantics. Retention survival and clearing live in
//! [`super::regeneration_tracker_lifecycle`].

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, generated, press, press_with, select_regen_row};
use crate::model::ids::PatternId;
use crate::model::note::LaneNote;
use crate::model::step::Lane;
use crate::ui::regeneration::Row;
use crate::ui::screen::{Screen, Tab};
use crate::ui::song::SongPane;
use crate::ui::test_support::{draw, row_text};

pub(super) fn ctrl_e(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('e'), KeyModifiers::CONTROL);
}

pub(super) fn quick_regenerate(app: &mut crate::ui::App, keep_seed: bool) {
    let modifiers = if keep_seed {
        KeyModifiers::CONTROL | KeyModifiers::SHIFT
    } else {
        KeyModifiers::CONTROL
    };
    press_with(app, KeyCode::Char('R'), modifiers);
}

pub(super) fn tracker_on_generated(app: &mut crate::ui::App) -> PatternId {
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

pub(super) fn type_seed(app: &mut crate::ui::App, digits: &str) {
    select_regen_row(app, Row::Seed);
    for digit in digits.chars() {
        press(app, KeyCode::Char(digit));
    }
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
    assert!(retained.form.freeze_state(Row::FreezeMelody));
    assert!(!retained.form.keep_seed);

    ctrl_e(&mut app);
    let prefilled = &app.regeneration.as_ref().unwrap().form;
    assert_eq!(prefilled.seed_text, "77", "seed prefilled");
    assert_eq!(prefilled.melo_density, density, "override prefilled");
    assert!(
        prefilled.freeze_state(Row::FreezeMelody),
        "freeze prefilled"
    );
    let rendered = frame_lines(&mut app).join("\n");
    assert!(rendered.contains("77"), "seed rendered: {rendered}");
    assert!(
        rendered.contains("freeze melody") && rendered.contains("[x]"),
        "freeze rendered: {rendered}"
    );

    // The Close action row stores the same way Esc does.
    select_regen_row(&mut app, Row::Close);
    press(&mut app, KeyCode::Enter);
    assert!(app.regeneration.is_none());
    assert_eq!(
        app.tracker_regeneration.as_ref().unwrap().form.seed_text,
        "77",
        "Close action stores the form too"
    );
}

#[test]
fn keep_seed_toggle_is_retained_and_prefilled_when_the_seed_stays_blank() {
    let (_directory, mut app, _log) = app();
    tracker_on_generated(&mut app);
    ctrl_e(&mut app);
    select_regen_row(&mut app, Row::KeepSeed);
    press(&mut app, KeyCode::Enter);
    assert!(app.regeneration.as_ref().unwrap().form.keep_seed);
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker_regeneration.as_ref().unwrap().form.keep_seed);

    ctrl_e(&mut app);
    assert!(app.regeneration.as_ref().unwrap().form.keep_seed);
    let rendered = frame_lines(&mut app).join("\n");
    assert!(
        rendered.contains("keep seed") && rendered.contains("on"),
        "keep seed prefilled on: {rendered}"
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

    // Closing the tracker clears the retained settings; a real Song-page
    // overlay still starts fresh and writes nothing.
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker.is_none());
    assert!(app.tracker_regeneration.is_none());
    app.pool_selection = Some(id);
    press(&mut app, KeyCode::Char('r'));
    assert!(app.regeneration.is_some());
    assert!(app.regeneration.as_ref().unwrap().form.seed_text.is_empty());
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker_regeneration.is_none());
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
fn blank_retained_seed_keeps_the_quick_shortcut_keep_seed_meaning() {
    let (_directory, mut app, _log) = app();
    let id = tracker_on_generated(&mut app);
    let first = seed(&app);
    ctrl_e(&mut app);
    // A preview is an overlay action only; it changes nothing and quick
    // regeneration still commits afterwards.
    select_regen_row(&mut app, Row::PreviewCandidate);
    press(&mut app, KeyCode::Enter);
    assert!(app.regeneration.as_ref().unwrap().result.is_some());
    assert_eq!(seed(&app), first, "preview takes no document change");
    press(&mut app, KeyCode::Esc);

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
