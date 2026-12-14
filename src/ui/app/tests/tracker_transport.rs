//! Tracker transport and playback: the start-row slice, the cursor seek, the one strip
//! inside the content area and auditions running alongside playback.

use ratatui::crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

use super::{app, lane, open_tracker, press};
use crate::model::note::LaneNote;
use crate::model::step::Lane;
use crate::ui::test_support::{Call, draw, row_text};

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
    assert!(content.contains("song"), "{content}");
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
