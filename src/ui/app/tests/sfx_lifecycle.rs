//! SFX saved-file lifecycle, active bindings and saved markers at the App seam.

use std::path::Path;

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{enter_sfx, press, press_with, retype, select_file_row};
use crate::sfx::SfxService;
use crate::sfx::storage::sfx_path;
use crate::ui::dialog::Dialog;
use crate::ui::files::FileKind;
use crate::ui::screen::Tab;
use crate::ui::sfx::SfxFocus;
use crate::ui::test_support::{draw, row_text};

fn type_chars(app: &mut crate::ui::App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

fn save_sfx(directory: &Path, name: &str, text: &str) {
    let mut service = SfxService::new(directory);
    service.set_voice_text(0, text.to_owned()).unwrap();
    service.save_as(name, true).unwrap();
}

fn frame(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 100, 30);
    (0..30).map(|y| row_text(&buffer, y)).collect()
}

fn ctrl_z(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('z'), KeyModifiers::CONTROL);
}

#[test]
fn renaming_the_active_saved_file_rebinds_and_untitled_rename_is_disabled() {
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Alpha", "c4");
    save_sfx(directory.path(), "Beta", "d4");
    enter_sfx(&mut app);

    // An untitled SFX refuses F2 Rename with the save-first status.
    press(&mut app, KeyCode::F(2));
    assert!(app.dialog.is_none());
    assert_eq!(app.status_message(), Some("save first"));

    // Opening Alpha from Files starts in Neutral focus.
    app.set_tab(Tab::Files);
    select_file_row(&mut app, FileKind::Sfx, "Alpha");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Sfx);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Alpha"));
    assert!(!app.sfx_dirty());
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);

    // Active rename moves the file, rebinds the name and keeps clean state.
    press(&mut app, KeyCode::F(2));
    retype(&mut app, "Active");
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Active"));
    assert!(sfx_path(directory.path(), "Active").exists());
    assert!(!sfx_path(directory.path(), "Alpha").exists());
    assert!(!app.sfx_dirty());
    assert!(frame(&mut app).contains("Active.bgmrat-sfx"));

    // Editing from Text focus makes the active SFX dirty.
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);
    type_chars(&mut app, " d4");
    assert!(app.sfx_dirty());

    // Renaming the active row from Files onto an existing name refuses
    // inline and leaves binding/dirty/content unchanged.
    app.set_tab(Tab::Files);
    select_file_row(&mut app, FileKind::Sfx, "Active");
    press(&mut app, KeyCode::F(2));
    retype(&mut app, "Beta");
    match app.dialog.as_ref().expect("inline rename error") {
        Dialog::Text {
            error: Some(message),
            ..
        } => {
            assert!(message.contains("already exists"), "{message}");
            assert!(app.status_message().unwrap().contains("already exists"));
        }
        other => panic!("expected inline error, got {other:?}"),
    }
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Active"));
    assert!(sfx_path(directory.path(), "Active").exists());
    assert!(sfx_path(directory.path(), "Beta").exists());
    assert!(app.sfx_dirty());
    press(&mut app, KeyCode::Esc);

    // Active SFX-tab rename rebinds and keeps dirty through the move.
    app.set_tab(Tab::Sfx);
    press(&mut app, KeyCode::F(2));
    retype(&mut app, "Active2");
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Active2"));
    assert!(sfx_path(directory.path(), "Active2").exists());
    assert!(!sfx_path(directory.path(), "Active").exists());
    assert!(app.sfx_dirty());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 d4"));
    assert!(
        app.files
            .iter()
            .any(|row| row.kind == FileKind::Sfx && row.name == "Active2")
    );
    assert!(
        !app.files
            .iter()
            .any(|row| row.kind == FileKind::Sfx && row.name == "Active")
    );
}

#[test]
fn deleting_the_active_saved_file_keeps_the_editor_open_untitled_and_dirty() {
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Active", "t120 c4");
    save_sfx(directory.path(), "Other", "d4");
    enter_sfx(&mut app);

    app.set_tab(Tab::Files);
    select_file_row(&mut app, FileKind::Sfx, "Active");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Sfx);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Active"));
    assert!(!app.sfx_dirty());
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);

    // Delete the open row from Files: the SFX stays open untitled and dirty.
    app.set_tab(Tab::Files);
    select_file_row(&mut app, FileKind::Sfx, "Active");
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(!sfx_path(directory.path(), "Active").exists());
    assert!(app.sfx.is_some(), "editor stays in memory");
    assert_eq!(
        app.tab(),
        Tab::Files,
        "row action stays on its originating tab"
    );
    assert_eq!(app.sfx.as_ref().unwrap().filename(), None);
    assert!(
        app.sfx_dirty(),
        "deleted active file leaves an untitled dirty SFX"
    );
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("t120 c4"));
    assert!(app.status_message().unwrap().contains("Deleted"));
    assert_eq!(
        app.files
            .iter()
            .map(|row| row.name.as_str())
            .collect::<Vec<_>>(),
        ["Other"]
    );

    // The SFX tab still shows the editor, now untitled and dirty.
    app.set_tab(Tab::Sfx);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    let text = frame(&mut app);
    assert!(text.contains("untitled*"), "{text}");
    assert!(text.contains("t120 c4"), "{text}");

    // Edit then undo on the now-untitled document keeps it dirty.
    press(&mut app, KeyCode::Tab);
    type_chars(&mut app, " e4");
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("t120 c4 e4"));
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("t120 c4"));
    assert!(
        app.sfx_dirty(),
        "undo cannot clear dirty without a bound filename"
    );
    assert_eq!(app.sfx.as_ref().unwrap().filename(), None);
    assert!(frame(&mut app).contains("untitled*"));
}
