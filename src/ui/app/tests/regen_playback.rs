//! Regeneration while playing: replacing a pattern's steps (Regenerate,
//! Rebuild, Generate pattern, Generate song) stops the transport that
//! compiled the old audio, and leaves every other transport running.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{
    activate, app, generated, open_pattern_target, open_song_target, open_tracker, press,
    press_with, set_pitch,
};
use crate::model::ids::PatternId;
use crate::model::step::Lane;
use crate::ui::generator::Row;
use crate::ui::playback::PlaybackKind;
use crate::ui::screen::Tab;
use crate::ui::test_support::{Call, CallLog};

fn count(log: &CallLog, stop: bool) -> usize {
    log.borrow()
        .iter()
        .filter(|call| match call {
            Call::Stop => stop,
            Call::Play { .. } => !stop,
            _ => false,
        })
        .count()
}

fn stops(log: &CallLog) -> usize {
    count(log, true)
}

fn plays(log: &CallLog) -> usize {
    count(log, false)
}

/// The first pattern the generated arrangement references.
fn arranged_pattern(app: &crate::ui::App) -> PatternId {
    app.song.as_ref().unwrap().arrangement[0]
}

fn steps_of(app: &crate::ui::App, id: PatternId) -> Vec<crate::model::step::Step> {
    app.song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .steps
        .clone()
}

/// Start the song transport from the Song page.
fn start_song(app: &mut crate::ui::App) {
    app.tab = Tab::Song;
    press(app, KeyCode::Char(' '));
    assert_eq!(app.playing, PlaybackKind::Song);
    assert!(app.is_playing());
}

#[test]
fn regenerating_the_playing_tracker_pattern_stops_it_and_replay_uses_the_new_steps() {
    let (_directory, mut app, log) = app();
    let id = open_tracker(&mut app);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.playing, PlaybackKind::Tracker);
    let before = steps_of(&app, id);
    log.borrow_mut().clear();

    press_with(&mut app, KeyCode::Char('r'), KeyModifiers::CONTROL);

    assert_ne!(
        steps_of(&app, id),
        before,
        "regeneration replaced the steps"
    );
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(!app.is_playing());
    assert_eq!(stops(&log), 1, "{:?}", log.borrow());
    assert_eq!(plays(&log), 0, "{:?}", log.borrow());

    // Playing again starts the new pattern from the transport.
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.playing, PlaybackKind::Tracker);
    assert_eq!(plays(&log), 1, "{:?}", log.borrow());
}

#[test]
fn rebuilding_the_playing_tracker_pattern_stops_it() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    let id = arranged_pattern(&app);
    app.pool_selection = Some(id);
    app.tab = Tab::Song;
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, id);
    set_pitch(&mut app, id, 0, Lane::Melody, 30);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.playing, PlaybackKind::Tracker);
    let undo = app.undo.len();
    log.borrow_mut().clear();

    press_with(&mut app, KeyCode::Char('b'), KeyModifiers::CONTROL);

    assert_eq!(app.undo.len(), undo + 1, "rebuild replaced the pattern");
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(!app.is_playing());
    assert_eq!(stops(&log), 1, "{:?}", log.borrow());
    assert_eq!(plays(&log), 0, "{:?}", log.borrow());
}

#[test]
fn regenerating_a_pattern_in_the_playing_song_stops_it() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    let id = arranged_pattern(&app);
    app.pool_selection = Some(id);
    start_song(&mut app);
    let before = steps_of(&app, id);

    // Opening the overlay alone must not stop the song; regenerating must.
    open_pattern_target(&mut app);
    assert_eq!(app.playing, PlaybackKind::Song);
    log.borrow_mut().clear();
    press_with(&mut app, KeyCode::Char('r'), KeyModifiers::CONTROL);

    assert_ne!(
        steps_of(&app, id),
        before,
        "regeneration replaced the steps"
    );
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(!app.is_playing());
    assert_eq!(stops(&log), 1, "{:?}", log.borrow());
    assert_eq!(plays(&log), 0, "{:?}", log.borrow());
}

#[test]
fn rebuilding_a_pattern_in_the_playing_song_stops_it() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    let id = arranged_pattern(&app);
    app.pool_selection = Some(id);
    set_pitch(&mut app, id, 0, Lane::Melody, 30);
    start_song(&mut app);
    open_pattern_target(&mut app);
    let undo = app.undo.len();
    log.borrow_mut().clear();

    activate(&mut app, Row::Rebuild);

    assert_eq!(app.undo.len(), undo + 1, "rebuild replaced the pattern");
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(!app.is_playing());
    assert_eq!(stops(&log), 1, "{:?}", log.borrow());
    assert_eq!(plays(&log), 0, "{:?}", log.borrow());
}

#[test]
fn generating_a_new_pattern_while_the_song_plays_stops_it() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    let patterns = app.song.as_ref().unwrap().patterns.len();
    start_song(&mut app);
    open_pattern_target(&mut app);
    log.borrow_mut().clear();

    activate(&mut app, Row::GeneratePattern);

    assert_eq!(
        app.song.as_ref().unwrap().patterns.len(),
        patterns + 1,
        "the new pattern was generated"
    );
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(!app.is_playing());
    assert_eq!(stops(&log), 1, "{:?}", log.borrow());
    assert_eq!(plays(&log), 0, "{:?}", log.borrow());
}

#[test]
fn generating_a_whole_song_while_it_plays_stops_it() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    start_song(&mut app);
    open_song_target(&mut app);
    activate(&mut app, Row::GenerateSong);
    assert!(app.dialog.is_some(), "a non-empty pool confirms first");
    log.borrow_mut().clear();

    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);

    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(!app.is_playing());
    assert_eq!(stops(&log), 1, "{:?}", log.borrow());
    assert_eq!(plays(&log), 0, "{:?}", log.borrow());
}

#[test]
fn regenerating_while_stopped_emits_no_stop() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    let id = arranged_pattern(&app);
    app.pool_selection = Some(id);
    open_pattern_target(&mut app);
    let undo = app.undo.len();
    log.borrow_mut().clear();

    press_with(&mut app, KeyCode::Char('r'), KeyModifiers::CONTROL);

    assert_eq!(app.undo.len(), undo + 1, "regeneration still ran");
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert_eq!(stops(&log), 0, "{:?}", log.borrow());
    assert_eq!(plays(&log), 0, "{:?}", log.borrow());
}

#[test]
fn regenerating_a_pattern_outside_the_playing_song_keeps_it_playing() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    app.new_empty_pattern();
    let extra = app.selected_pool().expect("the new pool pattern");
    assert!(
        !app.song.as_ref().unwrap().arrangement.contains(&extra),
        "the regenerated pattern is not arranged"
    );
    start_song(&mut app);
    open_pattern_target(&mut app);
    let undo = app.undo.len();
    log.borrow_mut().clear();

    press_with(&mut app, KeyCode::Char('r'), KeyModifiers::CONTROL);

    assert_eq!(app.undo.len(), undo + 1, "regeneration ran");
    assert_eq!(app.playing, PlaybackKind::Song);
    assert!(app.is_playing());
    assert_eq!(stops(&log), 0, "{:?}", log.borrow());
}

#[test]
fn regenerating_another_pattern_keeps_tracker_playback() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    let id = arranged_pattern(&app);
    app.pool_selection = Some(id);
    app.tab = Tab::Song;
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, id);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.playing, PlaybackKind::Tracker);

    app.copy_pattern(id);
    let other = app.selected_pool().expect("the copy is selected");
    assert_ne!(other, id);
    let before = steps_of(&app, other);
    log.borrow_mut().clear();

    crate::ui::pattern_actions::regenerate_tracker(&mut app, other, false);

    assert_ne!(steps_of(&app, other), before, "regeneration ran");
    assert_eq!(app.playing, PlaybackKind::Tracker);
    assert!(app.is_playing());
    assert_eq!(stops(&log), 0, "{:?}", log.borrow());
}

#[test]
fn regenerating_a_pool_pattern_keeps_a_library_preview_playing() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    let id = arranged_pattern(&app);
    app.set_tab(Tab::Library);
    crate::ui::library::show_page(&mut app, crate::ui::library::Page::Drums);
    app.library.item = 4;
    app.library.focus = crate::ui::library::LibraryFocus::Editor;
    app.library.row = 1;
    press(&mut app, KeyCode::Char('p'));
    assert_eq!(app.playing, PlaybackKind::Preview);
    let before = steps_of(&app, id);
    log.borrow_mut().clear();

    crate::ui::pattern_actions::regenerate_tracker(&mut app, id, false);

    assert_ne!(steps_of(&app, id), before, "regeneration ran");
    assert_eq!(app.playing, PlaybackKind::Preview);
    assert!(app.preview.is_some());
    assert!(app.is_playing());
    assert_eq!(stops(&log), 0, "{:?}", log.borrow());
}
