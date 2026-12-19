//! Ticket 02: layered key dispatch, block-tab ownership and hint routing.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{click_tab_label, enter_sfx, press, press_with, seed_song};
use crate::ui::dialog::Dialog;
use crate::ui::screen::Tab;
use crate::ui::sfx::SfxFocus;
use crate::ui::test_support::{Call, draw, row_text};

#[test]
fn layered_dispatch_runs_sfx_document_shortcuts_on_files_without_sfx_editor_keys() {
    let (directory, mut app, log) = super::app();
    seed_song(directory.path(), "SongOne");
    crate::ui::files::refresh(&mut app);
    enter_sfx(&mut app);
    press(&mut app, KeyCode::Char('c'));
    press(&mut app, KeyCode::Char('4'));
    app.set_tab(Tab::Files);

    // Undo / redo work on Files and mutate the active SFX.
    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));
    press_with(&mut app, KeyCode::Char('y'), KeyModifiers::CONTROL);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));

    // Save / Save As / Export on Files act on the active untitled SFX.
    for (code, modifiers) in [
        (KeyCode::Char('s'), KeyModifiers::CONTROL),
        (
            KeyCode::Char('S'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        ),
        (KeyCode::Char('e'), KeyModifiers::CONTROL),
    ] {
        press_with(&mut app, code, modifiers);
        match app.dialog.as_ref().expect("SFX Save As prompt") {
            Dialog::Text { title, .. } => assert_eq!(title, "Save SFX as"),
            other => panic!("expected SFX Save As, got {other:?}"),
        }
        press(&mut app, KeyCode::Esc);
    }

    // Quit / close guard the dirty SFX from Files; Cancel stays on Files.
    press_with(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    press(&mut app, KeyCode::Esc);
    assert!(!app.should_quit());
    press_with(&mut app, KeyCode::Char('w'), KeyModifiers::CONTROL);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    press(&mut app, KeyCode::Enter); // Cancel
    assert_eq!(app.tab(), Tab::Files);
    assert!(app.sfx.is_some());
    assert!(app.sfx_dirty());

    // Files keys stay local: F2 opens Rename song, F5 refreshes, not SFX play.
    crate::ui::files::refresh(&mut app);
    app.file_selection = app
        .files
        .iter()
        .position(|row| row.name == "SongOne")
        .unwrap();
    press(&mut app, KeyCode::F(2));
    match app.dialog.as_ref().expect("Rename song prompt") {
        Dialog::Text { title, .. } => assert_eq!(title, "Rename song"),
        other => panic!("expected Rename song, got {other:?}"),
    }
    press(&mut app, KeyCode::Esc);
    let before = log.borrow().len();
    press(&mut app, KeyCode::F(5));
    assert!(
        !log.borrow().iter().skip(before).any(|call| matches!(
            call,
            Call::SetLooped(_) | Call::MmlSynced { .. } | Call::MmlRaw { .. }
        )),
        "F5 refreshed Files instead of toggling SFX play/loop"
    );
    // Enter on Files guards the dirty SFX before opening the selected song;
    // Cancel keeps the SFX active and never installs a song alongside it.
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.tab(), Tab::Files);
    assert!(app.sfx.is_some());
    assert!(app.song.is_none());

    // Files `?` opens help and `]` cycles to the SFX tab.
    press(&mut app, KeyCode::Char('?'));
    assert!(app.help_open);
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.tab(), Tab::Sfx);

    // SFX-tab editor keys still work.
    press(&mut app, KeyCode::F(7));
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 2);

    // Close SFX from Files works and lands on the Song tab with a fresh song.
    app.set_tab(Tab::Files);
    press_with(&mut app, KeyCode::Char('w'), KeyModifiers::CONTROL);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert!(app.sfx.is_none());
    assert_eq!(app.tab(), Tab::Song);
    assert!(app.song.is_some());
    assert!(!app.is_dirty());
}

#[test]
fn hints_follow_the_active_tab_in_both_modes() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    let buffer = draw(&mut app, 120, 30);
    let hints = row_text(&buffer, 29);
    assert!(hints.contains("F5 play"), "{hints}");
    assert!(hints.contains("octave"), "{hints}");

    app.set_tab(Tab::Files);
    let buffer = draw(&mut app, 120, 30);
    let hints = row_text(&buffer, 29);
    assert!(hints.contains("n new song"), "{hints}");
    assert!(hints.contains("N new SFX"), "{hints}");
    assert!(hints.contains("F5 refresh"), "{hints}");
    assert!(!hints.contains("F5 play"), "{hints}");

    // Music mode keeps existing music hints on music pages; Files shows its
    // own keys in music mode too.
    let (_directory, mut app, _log) = super::app();
    let buffer = draw(&mut app, 120, 30);
    let hints = row_text(&buffer, 29);
    assert!(hints.contains("octave"), "{hints}");
    assert!(hints.contains("Ctrl+N new"), "{hints}");
    app.set_tab(Tab::Files);
    let buffer = draw(&mut app, 120, 30);
    let hints = row_text(&buffer, 29);
    assert!(hints.contains("N new SFX"), "{hints}");
    assert!(hints.contains("n new song"), "{hints}");
    assert!(!hints.contains("octave"), "{hints}");
}

#[test]
fn ctrl_o_is_unbound_on_both_enabled_tabs() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);
    let voice_before = app.sfx.as_ref().unwrap().voice(0).map(str::to_owned);
    app.status.clear();
    press_with(&mut app, KeyCode::Char('o'), KeyModifiers::CONTROL);
    assert_eq!(app.tab(), Tab::Sfx);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);
    assert_eq!(
        app.sfx.as_ref().unwrap().voice(0).map(str::to_owned),
        voice_before
    );
    assert!(!app.sfx_dirty());
    assert!(app.dialog.is_none());
    assert_eq!(app.status_message(), Some("Close SFX to return to music"));
    let buffer = draw(&mut app, 100, 30);
    let frame: String = (0..30).map(|y| row_text(&buffer, y)).collect();
    assert!(!frame.contains("Open SFX"), "no picker renders: {frame}");

    // Files also treats Ctrl+O as an ordinary unbound key: no picker, no
    // selection, dialog or status change.
    app.set_tab(Tab::Files);
    app.status.clear();
    let selection = app.file_selection;
    press_with(&mut app, KeyCode::Char('o'), KeyModifiers::CONTROL);
    assert_eq!(app.tab(), Tab::Files);
    assert_eq!(app.file_selection, selection);
    assert_eq!(app.status_message(), None);
    assert!(!app.sfx_dirty());
    assert!(app.dialog.is_none());
    assert!(!app.help_open);
    let buffer = draw(&mut app, 100, 30);
    let frame: String = (0..30).map(|y| row_text(&buffer, y)).collect();
    assert!(!frame.contains("Open SFX"), "no picker renders: {frame}");
}

#[test]
fn command_overlay_capture_stays_with_the_sfx_tab_after_mouse_switch_to_files() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    press(&mut app, KeyCode::Char('c'));
    press(&mut app, KeyCode::Char('4'));
    press_with(&mut app, KeyCode::Char('g'), KeyModifiers::CONTROL);
    assert_eq!(app.status_message(), Some("Converted to grid"));
    press(&mut app, KeyCode::Tab); // Text -> Grid
    assert_eq!(app.sfx_ui.focus, SfxFocus::Grid);
    press(&mut app, KeyCode::Right); // note cell -> command cell
    assert_eq!(app.sfx_ui.grid_column, 1);
    press(&mut app, KeyCode::Enter);
    let before = app
        .sfx_ui
        .command_editor
        .as_ref()
        .expect("command overlay open")
        .value();

    click_tab_label(&mut app, "Files");
    assert_eq!(app.tab(), Tab::Files);
    press(&mut app, KeyCode::Char('?'));
    assert!(
        app.help_open,
        "Files owns ? instead of the hidden command overlay"
    );
    assert_eq!(
        app.sfx_ui.command_editor.as_ref().unwrap().value(),
        before,
        "hidden overlay is not edited"
    );
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('x'));
    assert_eq!(app.sfx_ui.command_editor.as_ref().unwrap().value(), before);

    // Returning to the SFX tab restores the overlay's own key capture.
    app.set_tab(Tab::Sfx);
    press(&mut app, KeyCode::Char('V'));
    assert_eq!(
        app.sfx_ui.command_editor.as_ref().unwrap().value(),
        format!("{before}V")
    );
    press(&mut app, KeyCode::Esc);
    assert!(app.sfx_ui.command_editor.is_none());
}
