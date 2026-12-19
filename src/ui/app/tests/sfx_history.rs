//! SFX unified undo/redo, saved markers and history reset App-seam tests.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{paste, press, press_with, retype, select_file_row, type_text};
use crate::sfx::SfxService;
use crate::ui::dialog::Dialog;
use crate::ui::files::FileKind;
use crate::ui::screen::Tab;
use crate::ui::sfx::SfxFocus;

fn enter_sfx(app: &mut crate::ui::App) {
    super::enter_sfx(app);
}

fn type_chars(app: &mut crate::ui::App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

fn save_sfx(directory: &std::path::Path, name: &str, text: &str) {
    let mut service = SfxService::new(directory);
    service.set_voice_text(0, text.to_owned()).unwrap();
    service.save_as(name, true).unwrap();
}

fn ctrl_s(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('s'), KeyModifiers::CONTROL);
}

fn ctrl_shift_s(app: &mut crate::ui::App) {
    press_with(
        app,
        KeyCode::Char('S'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
}

fn ctrl_z(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('z'), KeyModifiers::CONTROL);
}

fn ctrl_y(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('y'), KeyModifiers::CONTROL);
}

#[test]
fn save_as_preserves_history_and_saved_markers_drive_undo_redo_dirty() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    type_chars(&mut app, "c4");
    ctrl_s(&mut app);
    type_text(&mut app, "First");
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("First"));
    assert!(!app.sfx_dirty());

    type_chars(&mut app, " d4");
    assert!(app.sfx_dirty());
    ctrl_shift_s(&mut app);
    match app.dialog.as_ref().expect("Save As prompt") {
        Dialog::Text { title, field, .. } => {
            assert_eq!(title, "Save SFX as");
            assert_eq!(field.value(), "First");
        }
        other => panic!("expected text prompt, got {other:?}"),
    }
    retype(&mut app, "Second");
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Second"));
    assert!(!app.sfx_dirty());

    // Undo to the pre-Save-As content is dirty under the new name, redo to
    // the new saved snapshot is clean again.
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Second"));
    assert!(app.sfx_dirty());
    ctrl_y(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 d4"));
    assert!(!app.sfx_dirty());

    // Undo back through the whole preserved history still works.
    ctrl_z(&mut app);
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));
    assert!(app.sfx_dirty(), "restored non-saved content stays dirty");
    ctrl_y(&mut app);
    ctrl_y(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 d4"));
    assert!(!app.sfx_dirty());

    // A new edit clears redo.
    ctrl_z(&mut app);
    press(&mut app, KeyCode::End);
    paste(&mut app, " e4");
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 e4"));
    assert!(app.sfx_dirty());
    ctrl_y(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 e4"));
    assert!(
        app.status_message()
            .unwrap()
            .to_lowercase()
            .contains("redo")
    );

    // Save keeps history and updates the saved marker.
    ctrl_s(&mut app);
    assert!(!app.sfx_dirty());
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    assert!(app.sfx_dirty());
    ctrl_y(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 e4"));
    assert!(!app.sfx_dirty());
}

#[test]
fn undo_redo_works_from_any_focus_with_typing_groups_and_structural_steps() {
    // Focus changes close typing groups; Ctrl+Z/Y work from grid focus.
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    type_chars(&mut app, "c4");
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Grid);
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));
    assert!(app.sfx_dirty(), "untitled undo keeps dirty");
    assert_eq!(app.status_message(), Some("Undone"));
    ctrl_y(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    assert_eq!(app.status_message(), Some("Redone"));
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);

    // Plain typing coalesces; newline and paste are separate steps.
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    type_chars(&mut app, "c4");
    press(&mut app, KeyCode::Enter);
    type_chars(&mut app, "d4");
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4\n"));
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));
    ctrl_y(&mut app);
    ctrl_y(&mut app);
    ctrl_y(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4\nd4"));

    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "c4");
    paste(&mut app, " d4");
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));

    // Typing in a different voice after focus/voice changes is separate.
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    type_chars(&mut app, "c");
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);
    type_chars(&mut app, "d");
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c"));
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));

    // Add/remove voice are atomic undoable structural steps.
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    type_chars(&mut app, "c4");
    press(&mut app, KeyCode::F(7));
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 2);
    assert_eq!(app.sfx_ui.selected_voice, 1);
    type_chars(&mut app, "d4");
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(1), Some(""));
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 1);
    assert_eq!(app.sfx_ui.selected_voice, 0);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));

    // New and Open reset history; undo then reports cannot undo.
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Saved", "c4");
    enter_sfx(&mut app);
    type_chars(&mut app, "c4");
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));
    app.set_tab(Tab::Files);
    select_file_row(&mut app, FileKind::Sfx, "Saved");
    press(&mut app, KeyCode::Enter); // load Saved (dirty guard shows)
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Saved"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    assert!(
        app.status_message()
            .unwrap()
            .to_lowercase()
            .contains("undo")
    );

    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), None);
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 1);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));
    assert!(!app.sfx_dirty());
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);
    type_chars(&mut app, "d4");
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));
    assert!(app.sfx_dirty(), "untitled edit then undo stays dirty");
}
