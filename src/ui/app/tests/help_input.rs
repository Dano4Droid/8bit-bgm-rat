//! The `?` help overlay pager: shell input and mouse seams.

use ratatui::crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

use super::{app, click, open_help, press, press_with, wheel};
use crate::ui::screen::{Screen, Tab};
use crate::ui::song::{PlayDrag, RangeHandle};
use crate::ui::strip::STRIP_WIDTH;
use crate::ui::test_support::{Call, draw};

#[test]
fn unmodified_arrows_page_and_modified_arrows_are_swallowed() {
    let (_directory, mut app, _log) = app();
    press(&mut app, KeyCode::Char('?'));
    assert_eq!(
        app.help_page_count, 1,
        "input before the first draw is inert"
    );
    press(&mut app, KeyCode::Down);
    assert_eq!(app.help_page, 0);

    draw(&mut app, 100, 30);
    let count = app.help_page_count;
    press(&mut app, KeyCode::Down);
    assert_eq!(app.help_page, 1);
    for _ in 0..count {
        press(&mut app, KeyCode::Down);
    }
    assert_eq!(app.help_page, count - 1, "Down clamps at the last page");
    press(&mut app, KeyCode::Up);
    assert_eq!(app.help_page, count - 2);

    for modifiers in [
        KeyModifiers::CONTROL,
        KeyModifiers::ALT,
        KeyModifiers::SHIFT,
    ] {
        press_with(&mut app, KeyCode::Down, modifiers);
        press_with(&mut app, KeyCode::Up, modifiers);
        assert_eq!(app.help_page, count - 2, "modified arrows do not page");
        assert!(app.help_open);
    }
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Char('['));
    press_with(&mut app, KeyCode::Char('s'), KeyModifiers::CONTROL);
    press_with(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    assert!(app.help_open, "swallowed keys never close help");
    assert_eq!(app.tab(), Tab::Song, "swallowed keys never switch tabs");
    assert!(!app.should_quit());
    assert!(app.dialog.is_none(), "Ctrl+S does not save under help");
    assert_eq!(app.help_page, count - 2);
}

#[test]
fn esc_and_question_close_from_any_page_and_reopening_resets_to_page_one() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 100, 30);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Esc);
    assert!(!app.help_open);

    press(&mut app, KeyCode::Char('?'));
    assert!(app.help_open);
    assert_eq!(app.help_page, 0, "reopening resets the page");
    assert_eq!(app.help_page_count, 1, "reopening resets the stored count");
    press(&mut app, KeyCode::Down);
    assert_eq!(app.help_page, 0, "still inert before the next draw");

    draw(&mut app, 100, 30);
    press(&mut app, KeyCode::Down);
    assert_eq!(app.help_page, 1);
    press(&mut app, KeyCode::Char('?'));
    assert!(!app.help_open);
}

#[test]
fn help_blocks_tab_and_content_clicks_wheel_pages_help_and_the_strip_stays_live() {
    let (directory, mut app, log) = app();
    for name in ["A", "B", "C", "D"] {
        super::seed_song(directory.path(), name);
    }
    crate::ui::songs::refresh(&mut app);
    open_help(&mut app, 100, 30);
    log.borrow_mut().clear();
    let page = app.help_page;

    click(&mut app, 25, 1);
    assert_eq!(app.tab(), Tab::Song, "tab clicks are blocked");
    click(&mut app, 4, 5);
    assert_eq!(app.song_selection, 0, "content clicks are blocked");
    wheel(&mut app, 10, 5, true);
    assert_eq!(app.help_page, page + 1, "the wheel pages help forward");
    assert_eq!(
        app.song_selection, 0,
        "the wheel does not scroll the page beneath"
    );
    wheel(&mut app, 10, 5, false);
    assert_eq!(app.help_page, page, "the wheel pages help backward");
    assert_eq!(app.song_selection, 0);

    wheel(&mut app, 2, 28, true);
    wheel(&mut app, 2, 28, false);
    wheel(&mut app, STRIP_WIDTH - 1, 28, true);
    assert_eq!(
        app.help_page, page,
        "the wheel over the strip does not page"
    );
    assert_eq!(
        app.input_octave(),
        2,
        "the wheel over the strip changes nothing"
    );

    click(&mut app, 2, 28);
    assert_eq!(
        log.borrow().as_slice(),
        &[Call::Note(0, 0)],
        "strip keys audition"
    );
    click(&mut app, STRIP_WIDTH - 1, 28);
    assert_eq!(app.input_octave(), 3, "octave arrows stay live");
    click(&mut app, 0, 27);
    assert_eq!(app.input_octave(), 2);
    assert!(app.help_open);
}

#[test]
fn an_active_range_drag_stays_live_while_help_is_open() {
    let (_directory, mut app, _log) = app();
    super::generated(&mut app);
    app.tab = Tab::Song;
    draw(&mut app, 100, 30);
    let (rect, len) = app.range_strip.expect("range strip");
    app.song.as_mut().expect("song").playback.play_end = 0;
    app.mark_edited();
    app.play_drag = Some(PlayDrag::Handle(RangeHandle::End));

    press(&mut app, KeyCode::Char('?'));
    draw(&mut app, 100, 30);
    assert_eq!(app.play_drag, Some(PlayDrag::Handle(RangeHandle::End)));
    app.handle_mouse(MouseEvent {
        kind: MouseEventKind::Drag(MouseButton::Left),
        column: rect.right() - 1,
        row: rect.y,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(
        app.song.as_ref().expect("song").playback.play_end,
        len - 1,
        "the drag still moves the range end under help"
    );
}

#[test]
fn wheel_pages_one_page_per_event_and_clamps_at_both_ends() {
    let (directory, mut app, _log) = app();
    for name in ["A", "B", "C", "D"] {
        super::seed_song(directory.path(), name);
    }
    crate::ui::songs::refresh(&mut app);
    draw(&mut app, 100, 30);
    press(&mut app, KeyCode::Char('?'));
    assert_eq!(app.help_page_count, 1, "no draw has stored a count yet");
    wheel(&mut app, 10, 5, true);
    assert_eq!(app.help_page, 0, "the wheel is inert before the first draw");
    assert_eq!(
        app.song_selection, 0,
        "the wheel does not fall through to the Songs list beneath"
    );
    wheel(&mut app, 10, 5, false);
    assert_eq!(app.help_page, 0);

    draw(&mut app, 100, 30);
    let count = app.help_page_count;
    assert!(count > 1, "100x30 paginates help");
    wheel(&mut app, 10, 5, false);
    assert_eq!(app.help_page, 0, "wheel up clamps at the first page");
    wheel(&mut app, 10, 5, true);
    assert_eq!(app.help_page, 1, "one wheel event advances one page");
    wheel(&mut app, 10, 5, true);
    assert_eq!(app.help_page, 2, "each wheel event advances one more page");
    wheel(&mut app, 10, 5, false);
    assert_eq!(app.help_page, 1, "wheel up goes back one page");
    for _ in 0..count {
        wheel(&mut app, 10, 5, true);
    }
    assert_eq!(
        app.help_page,
        count - 1,
        "wheel down clamps at the last page"
    );
    wheel(&mut app, 10, 5, true);
    assert_eq!(app.help_page, count - 1);
    assert_eq!(app.song_selection, 0, "the Songs list never scrolled");
}

#[test]
fn wheel_over_help_does_not_scroll_the_configs_list_beneath() {
    let (_directory, mut app, _log) = app();
    for name in ["T1", "T2", "T3"] {
        app.prompt_new_template();
        super::type_text(&mut app, name);
    }
    assert_eq!(app.templates.len(), 3);
    app.tab = Tab::Configs;
    open_help(&mut app, 100, 30);

    wheel(&mut app, 10, 5, true);
    assert_eq!(app.help_page, 1, "the wheel pages help");
    assert_eq!(
        app.template_selection, 0,
        "the wheel does not scroll the Configs list beneath"
    );
    wheel(&mut app, 10, 5, false);
    assert_eq!(app.help_page, 0);
    assert_eq!(app.template_selection, 0);
}

#[test]
fn help_opened_over_the_tracker_preserves_it_underneath() {
    let (_directory, mut app, _log) = app();
    super::open_tracker(&mut app);
    press(&mut app, KeyCode::Char('?'));
    assert_eq!(app.current_screen(), Screen::Help);
    assert!(app.tracker.is_some());
    draw(&mut app, 100, 30);
    assert_eq!(app.current_screen(), Screen::Help);
    wheel(&mut app, 10, 5, true);
    assert_eq!(app.help_page, 1, "the wheel pages help over the tracker");
    assert!(app.tracker.is_some(), "the tracker stays underneath");
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.current_screen(), Screen::Tracker);
}
