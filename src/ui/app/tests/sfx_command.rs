//! SFX command-cell overlay, bracketed paste, validation and undo at the App
//! shell seam.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{paste, press, press_with};
use crate::ui::screen::Tab;
use crate::ui::test_support::{draw, row_text};

fn enter_sfx(app: &mut crate::ui::App) {
    app.set_tab(Tab::Sfx);
    assert!(app.sfx.is_some());
}

fn ctrl(app: &mut crate::ui::App, key: char) {
    press_with(app, KeyCode::Char(key), KeyModifiers::CONTROL);
}

fn frame(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 100, 30);
    (0..30).map(|y| row_text(&buffer, y)).collect()
}

fn open_row_command(app: &mut crate::ui::App) {
    if app.sfx_ui.focus != crate::ui::sfx::SfxFocus::Grid {
        press(app, KeyCode::Tab);
    }
    assert_eq!(app.sfx_ui.focus, crate::ui::sfx::SfxFocus::Grid);
    press(app, KeyCode::Home);
    while app.sfx_ui.grid_column < 1 {
        press(app, KeyCode::Right);
    }
    while app.sfx_ui.grid_column > 1 {
        press(app, KeyCode::Left);
    }
    assert_eq!(app.sfx_ui.grid_column, 1);
    press(app, KeyCode::Enter);
    assert!(app.sfx_ui.command_editor.is_some(), "overlay opened");
}

#[test]
fn command_overlay_commits_cancels_rejects_invalid_and_accepts_paste() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "c4 d4");
    ctrl(&mut app, 'g');
    open_row_command(&mut app);
    let text = frame(&mut app);
    assert!(text.contains("Command voice 1 row 0"), "{text}");

    for character in "V50 ".chars() {
        press(&mut app, KeyCode::Char(character));
    }
    paste(&mut app, "@2");
    assert_eq!(
        app.sfx_ui.command_editor.as_ref().unwrap().value(),
        "V50 @2"
    );
    press(&mut app, KeyCode::Enter);
    assert!(app.sfx_ui.command_editor.is_none());
    assert_eq!(app.sfx.as_ref().unwrap().grid_command(0, 0), Some("V50 @2"));
    assert_eq!(
        app.sfx.as_ref().unwrap().voice(0),
        Some("T120 V50 @2 C4 D4")
    );
    assert!(app.sfx_dirty());

    // Esc cancels and restores the previous value.
    open_row_command(&mut app);
    paste(&mut app, " @3");
    press(&mut app, KeyCode::Esc);
    assert!(app.sfx_ui.command_editor.is_none());
    assert_eq!(app.sfx.as_ref().unwrap().grid_command(0, 0), Some("V50 @2"));
    assert_eq!(
        app.sfx.as_ref().unwrap().voice(0),
        Some("T120 V50 @2 C4 D4")
    );

    // Invalid commits show the error and keep the previous cell value.
    open_row_command(&mut app);
    for _ in 0.."V50 @2".len() {
        press(&mut app, KeyCode::Backspace);
    }
    paste(&mut app, "c4");
    press(&mut app, KeyCode::Enter);
    let editor = app.sfx_ui.command_editor.as_ref().expect("stays open");
    assert!(
        editor.error.as_deref().unwrap().contains("notes"),
        "{:?}",
        editor.error
    );
    assert_eq!(app.sfx.as_ref().unwrap().grid_command(0, 0), Some("V50 @2"));
    assert_eq!(
        app.sfx.as_ref().unwrap().voice(0),
        Some("T120 V50 @2 C4 D4")
    );
    assert!(
        app.status_message().unwrap().contains("notes"),
        "{:?}",
        app.status_message()
    );
    let text = frame(&mut app);
    assert!(text.contains("notes"), "validation error visible: {text}");
    press(&mut app, KeyCode::Esc);
    assert!(app.sfx_ui.command_editor.is_none());

    // Long snippets wrap and scroll in the overlay and commit verbatim.
    open_row_command(&mut app);
    for _ in 0.."V50 @2".len() {
        press(&mut app, KeyCode::Backspace);
    }
    let long = "@ENV1{127,10,64,20,30,40,50,60,70} @VIB1{24,12,100} @GLI1{*,*} K-2 Y25 @2 V90";
    paste(&mut app, long);
    let text = frame(&mut app);
    assert!(text.contains("Command voice 1 row 0"), "{text}");
    assert!(text.contains("Y25"), "wrapped tail visible: {text}");
    press(&mut app, KeyCode::Home);
    let text = frame(&mut app);
    assert!(
        text.contains("@ENV1"),
        "cursor moved to wrapped first line: {text}"
    );
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Enter);
    assert!(
        app.sfx_ui.command_editor.is_none(),
        "{:?}",
        app.sfx_ui.command_editor
    );
    assert_eq!(app.sfx.as_ref().unwrap().grid_command(0, 0), Some(long));
    assert!(app.sfx.as_ref().unwrap().validate().is_ok());

    // Undo/redo cover command commits atomically with regenerated MML.
    ctrl(&mut app, 'z');
    assert_eq!(app.sfx.as_ref().unwrap().grid_command(0, 0), Some("V50 @2"));
    ctrl(&mut app, 'y');
    assert_eq!(app.sfx.as_ref().unwrap().grid_command(0, 0), Some(long));
}

#[test]
fn command_hover_edit_on_hold_row_rearticulates_via_shell() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "c4");
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char(' '));
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Enter);
    assert!(app.sfx_ui.command_editor.is_some());
    paste(&mut app, "V50");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T120 C4 V50 C4"));
    assert_eq!(app.sfx.as_ref().unwrap().grid_command(0, 1), Some("V50"));
}

#[test]
fn virtual_voice_end_tail_cell_edits_timed_and_eventless_voices() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "c4 @2");
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Right);
    assert_eq!(app.sfx_ui.grid_row, 1);
    press(&mut app, KeyCode::Enter);
    let editor = app.sfx_ui.command_editor.as_ref().expect("tail overlay");
    assert!(editor.is_tail);
    assert_eq!(editor.value(), "@2");
    press(&mut app, KeyCode::Home);
    paste(&mut app, "V50 ");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.sfx.as_ref().unwrap().grid_tail(0), Some("V50 @2"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T120 C4 V50 @2"));

    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "V50 @2");
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Enter);
    let editor = app.sfx_ui.command_editor.as_ref().expect("eventless tail");
    assert!(editor.is_tail);
    assert_eq!(editor.value(), "V50 @2");
    paste(&mut app, " @3");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.sfx.as_ref().unwrap().grid_tail(0), Some("V50 @2 @3"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T120 V50 @2 @3"));
    ctrl(&mut app, 'z');
    assert_eq!(app.sfx.as_ref().unwrap().grid_tail(0), Some("V50 @2"));
}
