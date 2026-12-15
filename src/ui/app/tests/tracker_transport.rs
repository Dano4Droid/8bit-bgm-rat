//! Tracker transport and playback: the start-row slice, the cursor seek, the one strip
//! inside the content area and auditions running alongside playback.

use ratatui::crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

use super::{app, lane, open_tracker, press};
use crate::model::note::LaneNote;
use crate::model::step::Lane;
use crate::ui::playback::PlaybackKind;
use crate::ui::test_support::{Call, draw, row_text};

/// A fresh one-pattern, one-slot song on the Song page, pool focused, with
/// the tracker still closed.
fn one_slot_song(app: &mut crate::ui::App) -> u64 {
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().expect("a pool pattern exists");
    app.song.as_mut().unwrap().arrangement = vec![id];
    app.song.as_mut().unwrap().playback.play_start = 0;
    app.song.as_mut().unwrap().playback.play_end = 0;
    app.tab = crate::ui::screen::Tab::Song;
    app.song_focus = crate::ui::song::SongPane::Pool;
    app.pool_selection = Some(id);
    id
}

#[test]
fn the_tracker_transport_passes_the_start_row_slice_and_cursor_seek() {
    let (_directory, mut app, log) = app();
    let _id = open_tracker(&mut app);
    let compiled = {
        let song = app.song.as_ref().unwrap();
        let tracker = app.tracker.as_ref().unwrap();
        let mut one_bar = song.clone();
        one_bar.patterns = vec![song.pattern(tracker.pattern_id).unwrap().clone()];
        one_bar.arrangement = vec![tracker.pattern_id];
        crate::tracker::compile::compile(&one_bar).unwrap()
    };
    let start_tick = compiled.step_tick_offsets[4];
    let cursor_tick = compiled.step_tick_offsets[6];
    app.tracker.as_mut().unwrap().start_row = Some(4);
    app.tracker.as_mut().unwrap().cursor_step = 6;
    log.borrow_mut().clear();
    press(&mut app, KeyCode::Enter);
    let calls = log.borrow();
    let play = calls
        .iter()
        .find_map(|call| match call {
            Call::Play {
                start_slot,
                end_slot,
                slice_start_tick,
                seek_tick,
                looped,
            } => Some((
                *start_slot,
                *end_slot,
                *slice_start_tick,
                *seek_tick,
                *looped,
            )),
            _ => None,
        })
        .expect("tracker played");
    assert_eq!(play, (0, 0, start_tick, cursor_tick - start_tick, true));
    drop(calls);
    app.refresh_playback_view();
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tracker.as_ref().unwrap().cursor_step, 0);
}

#[test]
fn the_tracker_and_song_page_render_inside_the_content_area() {
    let (_directory, mut app, _log) = app();
    let _id = open_tracker(&mut app);
    let buffer = draw(&mut app, 100, 30);
    let content: String = (2u16..26).map(|y| row_text(&buffer, y)).collect();
    assert!(content.contains("Tracker"), "{content}");
    assert!(content.contains("melody"), "{content}");
    assert!(content.contains("tempo"), "{content}");
    assert!(row_text(&buffer, 26).contains('▄'), "strip stays visible");

    press(&mut app, KeyCode::Esc);
    assert!(app.tracker.is_none());
    let buffer = draw(&mut app, 100, 30);
    let content: String = (2u16..26).map(|y| row_text(&buffer, y)).collect();
    assert!(content.contains("Pattern pool"), "{content}");
    assert!(content.contains("Arrangement"), "{content}");
    assert!(content.contains("play 0-0"), "{content}");
}

#[test]
fn a_mouse_release_on_the_octave_arrows_does_not_stop_the_transport() {
    let (_directory, mut app, log) = app();
    let _id = open_tracker(&mut app);
    press(&mut app, KeyCode::Enter);
    assert!(app.is_playing(), "tracker loop started");
    log.borrow_mut().clear();

    let buffer = draw(&mut app, 100, 30);
    let bar_row_text = row_text(&buffer, 26);
    let arrow_x = bar_row_text
        .chars()
        .position(|c| c == '<')
        .expect("octave-down arrow on the bar row") as u16;

    app.handle_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: arrow_x,
        row: 26,
        modifiers: KeyModifiers::NONE,
    });
    app.handle_mouse(MouseEvent {
        kind: MouseEventKind::Up(MouseButton::Left),
        column: arrow_x,
        row: 26,
        modifiers: KeyModifiers::NONE,
    });

    let calls = log.borrow();
    assert_eq!(
        calls
            .iter()
            .filter(|call| matches!(call, Call::StopPreview))
            .count(),
        1,
        "mouse release stops exactly the audition: {calls:?}"
    );
    assert!(
        calls.iter().all(|call| !matches!(call, Call::Stop)),
        "mouse release on the octave arrow must not stop the transport: {calls:?}"
    );
    drop(calls);
    assert!(
        app.is_playing(),
        "transport still playing after arrow release"
    );
    assert_eq!(app.playing, crate::ui::playback::PlaybackKind::Tracker);
    press(&mut app, KeyCode::Enter);
}

#[test]
fn a_drum_entry_does_not_audition_during_playback_through_the_tracker_transport() {
    let (_directory, mut app, log) = app();
    let _id = open_tracker(&mut app);
    app.tracker.as_mut().unwrap().column = 4;
    press(&mut app, KeyCode::Enter);
    assert!(app.is_playing(), "tracker loop started");
    log.borrow_mut().clear();
    press(&mut app, KeyCode::Char('1'));
    let id = app.tracker.as_ref().unwrap().pattern_id;
    assert_eq!(lane(&app, id, 0, Lane::Drums).note, LaneNote::Hold);
    assert!(
        log.borrow()
            .iter()
            .all(|call| !matches!(call, Call::Instrument(..)))
    );
    press(&mut app, KeyCode::Enter);
}

#[test]
fn entering_the_tracker_stops_the_song_without_starting_the_tracker() {
    let (_directory, mut app, log) = app();
    let id = one_slot_song(&mut app);
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.playing, PlaybackKind::Song);
    assert!(app.is_playing());
    app.refresh_playback_view();
    assert!(
        app.step_view.is_some(),
        "song playhead publishes a step view"
    );
    log.borrow_mut().clear();

    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tracker.as_ref().unwrap().pattern_id, id);
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(!app.is_playing());
    assert!(app.step_view.is_none(), "stopping clears the step view");
    let calls = log.borrow().clone();
    assert_eq!(
        calls
            .iter()
            .filter(|call| matches!(call, Call::Stop))
            .count(),
        1,
        "{calls:?}"
    );
    assert!(
        !calls.iter().any(|call| matches!(call, Call::Play { .. })),
        "entering the tracker must not start it: {calls:?}"
    );

    // The tracker transport still starts and stops normally from inside.
    log.borrow_mut().clear();
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.playing, PlaybackKind::Tracker);
    assert!(app.is_playing());
    let calls = log.borrow().clone();
    assert!(
        calls.iter().any(|call| matches!(call, Call::Play { .. })),
        "{calls:?}"
    );
    assert!(
        !calls.iter().any(|call| matches!(call, Call::Stop)),
        "{calls:?}"
    );

    log.borrow_mut().clear();
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker.is_none(), "Esc closes the tracker");
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(!app.is_playing());
    let calls = log.borrow().clone();
    assert!(
        calls.iter().any(|call| matches!(call, Call::Stop)),
        "closing stops tracker playback: {calls:?}"
    );
}

#[test]
fn entering_the_tracker_while_stopped_emits_no_stop() {
    let (_directory, mut app, log) = app();
    let _id = one_slot_song(&mut app);
    assert_eq!(app.playing, PlaybackKind::Stopped);
    log.borrow_mut().clear();

    press(&mut app, KeyCode::Enter);
    assert!(app.tracker.is_some(), "tracker opens from the pool");
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(!app.is_playing());
    let calls = log.borrow().clone();
    assert!(
        !calls.iter().any(|call| matches!(call, Call::Stop)),
        "opening while stopped must not stop: {calls:?}"
    );
    assert!(
        !calls.iter().any(|call| matches!(call, Call::Play { .. })),
        "entering the tracker must not start it: {calls:?}"
    );
    press(&mut app, KeyCode::Esc);
}

#[test]
fn a_failed_tracker_open_leaves_song_playback_untouched() {
    let (_directory, mut app, log) = app();
    let _id = one_slot_song(&mut app);
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.playing, PlaybackKind::Song);
    assert!(app.is_playing());
    log.borrow_mut().clear();

    crate::ui::tracker::open(&mut app, u64::MAX, None);
    assert!(app.tracker.is_none(), "a missing pattern opens nothing");
    assert_eq!(app.playing, PlaybackKind::Song);
    assert!(app.is_playing());
    let calls = log.borrow().clone();
    assert!(
        !calls.iter().any(|call| matches!(call, Call::Stop)),
        "a failed open must not stop playback: {calls:?}"
    );
    app.stop_transport();
}
