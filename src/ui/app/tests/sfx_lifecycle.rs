//! SFX file lifecycle, picker and saved-binding App-seam tests.

use std::path::Path;

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{press, press_with, retype};
use crate::sfx::SfxService;
use crate::ui::dialog::Dialog;
use crate::ui::screen::Tab;
use crate::ui::test_support::{draw, row_text};

fn enter_sfx(app: &mut crate::ui::App) {
    app.set_tab(Tab::Sfx);
    assert!(app.sfx.is_some());
}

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

fn sfx_path(directory: &Path, name: &str) -> std::path::PathBuf {
    directory.join("sfx").join(format!("{name}.bgmrat-sfx"))
}

fn picker_names(app: &crate::ui::App) -> Vec<String> {
    app.sfx_ui
        .picker
        .as_ref()
        .expect("picker open")
        .entries
        .iter()
        .map(|entry| entry.name.clone())
        .collect()
}

fn frame(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 100, 30);
    (0..30).map(|y| row_text(&buffer, y)).collect()
}

fn ctrl_o(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('o'), KeyModifiers::CONTROL);
}

fn ctrl_z(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('z'), KeyModifiers::CONTROL);
}

#[test]
fn picker_renames_deletes_refreshes_and_surfaces_errors() {
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Alpha", "c4");
    save_sfx(directory.path(), "Beta", "d4");
    save_sfx(directory.path(), "Gamma", "e4");
    enter_sfx(&mut app);
    ctrl_o(&mut app);
    assert_eq!(picker_names(&app), ["Alpha", "Beta", "Gamma"]);
    assert_eq!(app.sfx_ui.picker.as_ref().unwrap().selection, 0);

    // Invalid rename stays inline and leaves the file/list untouched.
    press(&mut app, KeyCode::F(2));
    match app.dialog.as_ref().expect("rename prompt") {
        Dialog::Text { title, field, .. } => {
            assert_eq!(title, "Rename SFX");
            assert_eq!(field.value(), "Alpha");
        }
        other => panic!("expected rename prompt, got {other:?}"),
    }
    retype(&mut app, "bad:name");
    assert!(matches!(
        app.dialog,
        Some(Dialog::Text { error: Some(_), .. })
    ));
    assert!(app.status_message().unwrap().starts_with("sfx name"));
    assert!(sfx_path(directory.path(), "Alpha").exists());
    press(&mut app, KeyCode::Esc);
    assert!(sfx_path(directory.path(), "Alpha").exists());

    // Rename refreshes the list and selects the renamed entry.
    press(&mut app, KeyCode::F(2));
    retype(&mut app, "Renamed");
    assert!(app.dialog.is_none());
    assert!(!sfx_path(directory.path(), "Alpha").exists());
    assert!(sfx_path(directory.path(), "Renamed").exists());
    assert_eq!(picker_names(&app), ["Beta", "Gamma", "Renamed"]);
    assert_eq!(app.sfx_ui.picker.as_ref().unwrap().selection, 2);
    assert!(app.status_message().unwrap().contains("Renamed"));

    // Delete cancels on Enter (non-destructive default), then confirms.
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Up);
    assert_eq!(app.sfx_ui.picker.as_ref().unwrap().selection, 0);
    press(&mut app, KeyCode::Delete);
    match app.dialog.as_ref().expect("delete confirm") {
        Dialog::Confirm { confirm, .. } => {
            assert!(confirm.prompt.contains("Delete SFX Beta"), "{confirm:?}");
        }
        other => panic!("expected confirm, got {other:?}"),
    }
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_none());
    assert!(sfx_path(directory.path(), "Beta").exists());
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(!sfx_path(directory.path(), "Beta").exists());
    assert_eq!(picker_names(&app), ["Gamma", "Renamed"]);
    assert_eq!(app.sfx_ui.picker.as_ref().unwrap().selection, 0);
    assert!(app.status_message().unwrap().contains("Deleted"));

    // Refresh rescans the folder and clamps the selection.
    save_sfx(directory.path(), "Delta", "f4");
    press(&mut app, KeyCode::Char('r'));
    assert_eq!(picker_names(&app), ["Delta", "Gamma", "Renamed"]);
    assert_eq!(app.sfx_ui.picker.as_ref().unwrap().selection, 0);

    // Delete failure is surfaced when the file vanished after listing.
    press(&mut app, KeyCode::Down); // Gamma
    std::fs::remove_file(sfx_path(directory.path(), "Gamma")).unwrap();
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_none());
    assert!(
        app.status_message()
            .is_some_and(|message| !message.is_empty()),
        "delete error surfaced"
    );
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

    ctrl_o(&mut app);
    press(&mut app, KeyCode::Enter); // Alpha
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Alpha"));
    assert!(!app.sfx_dirty());

    // Active rename moves the file, rebinds the name and keeps clean state.
    press(&mut app, KeyCode::F(2));
    retype(&mut app, "Active");
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Active"));
    assert!(sfx_path(directory.path(), "Active").exists());
    assert!(!sfx_path(directory.path(), "Alpha").exists());
    assert!(!app.sfx_dirty());
    assert!(frame(&mut app).contains("Active.bgmrat-sfx"));

    // Existing target refuses inline, leaves binding/dirty/content unchanged.
    type_chars(&mut app, " d4");
    assert!(app.sfx_dirty());
    ctrl_o(&mut app);
    assert_eq!(picker_names(&app), ["Active", "Beta"]);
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

    // Active picker rename rebinds and keeps dirty through the move.
    press(&mut app, KeyCode::F(2));
    retype(&mut app, "Active2");
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Active2"));
    assert!(sfx_path(directory.path(), "Active2").exists());
    assert!(!sfx_path(directory.path(), "Active").exists());
    assert!(app.sfx_dirty());
    assert_eq!(picker_names(&app), ["Active2", "Beta"]);
    assert_eq!(app.sfx_ui.picker.as_ref().unwrap().selection, 0);
}

#[test]
fn deleting_the_active_saved_file_keeps_the_editor_open_untitled_and_dirty() {
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Active", "t120 c4");
    save_sfx(directory.path(), "Other", "d4");
    enter_sfx(&mut app);
    ctrl_o(&mut app);
    press(&mut app, KeyCode::Enter); // Active
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Active"));
    assert!(!app.sfx_dirty());

    ctrl_o(&mut app);
    assert_eq!(picker_names(&app), ["Active", "Other"]);
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(!sfx_path(directory.path(), "Active").exists());
    assert!(app.sfx.is_some(), "editor stays in memory");
    assert_eq!(app.tab(), Tab::Sfx, "SFX mode remains active");
    assert_eq!(app.sfx.as_ref().unwrap().filename(), None);
    assert!(
        app.sfx_dirty(),
        "deleted active file leaves an untitled dirty SFX"
    );
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("t120 c4"));
    assert_eq!(picker_names(&app), ["Other"]);
    assert_eq!(app.sfx_ui.picker.as_ref().unwrap().selection, 0);
    assert!(app.status_message().unwrap().contains("Deleted"));

    press(&mut app, KeyCode::Esc);
    let text = frame(&mut app);
    assert!(text.contains("untitled*"), "{text}");
    assert!(text.contains("t120 c4"), "{text}");

    // Edit then undo on the now-untitled document keeps it dirty.
    type_chars(&mut app, " e4");
    ctrl_z(&mut app);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("t120 c4"));
    assert!(
        app.sfx_dirty(),
        "undo cannot clear dirty without a bound filename"
    );
    assert_eq!(app.sfx.as_ref().unwrap().filename(), None);
    assert!(frame(&mut app).contains("untitled*"));
}

#[test]
fn picker_browsing_rename_and_delete_do_not_guard_a_dirty_draft() {
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Alpha", "d4");
    save_sfx(directory.path(), "Beta", "e4");
    enter_sfx(&mut app);
    type_chars(&mut app, "c4 f4");
    assert!(app.sfx_dirty());

    ctrl_o(&mut app);
    assert!(app.sfx_ui.picker.is_some());
    assert!(app.dialog.is_none(), "opening the picker never guards");

    press(&mut app, KeyCode::F(2));
    assert!(matches!(app.dialog, Some(Dialog::Text { .. })));
    retype(&mut app, "Renamed");
    assert!(app.dialog.is_none());
    assert!(sfx_path(directory.path(), "Renamed").exists());
    assert!(app.status_message().unwrap().contains("Renamed"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 f4"));
    assert!(app.sfx_dirty());
    assert_eq!(picker_names(&app), ["Beta", "Renamed"]);
    assert_eq!(app.sfx_ui.picker.as_ref().unwrap().selection, 1);

    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Delete);
    assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(!sfx_path(directory.path(), "Beta").exists());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 f4"));
    assert!(app.sfx_dirty());
    assert_eq!(picker_names(&app), ["Renamed"]);

    press(&mut app, KeyCode::Char('R'));
    assert!(app.sfx_ui.picker.is_some());
    assert!(app.dialog.is_none());

    // Choosing a file to load finally runs the dirty guard; Cancel stays in
    // the picker with the draft/editor untouched.
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    assert!(app.sfx_ui.picker.is_some());
    press(&mut app, KeyCode::Enter); // Cancel is the default
    assert!(app.dialog.is_none());
    assert!(app.sfx_ui.picker.is_some());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 f4"));
    assert!(app.sfx_dirty());

    // Discard loads the selected saved file and closes the picker.
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(app.sfx_ui.picker.is_none());
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Renamed"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("d4"));
    assert!(!app.sfx_dirty());
}
