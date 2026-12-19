//! Ticket 06: Files rename, delete and refresh for both file kinds.

use ratatui::crossterm::event::KeyCode;

use super::{app, click, press, retype, seed_sfx, seed_song};
use crate::sfx::storage::sfx_path;
use crate::storage::song_path;
use crate::ui::dialog::Dialog;
use crate::ui::files::{self, FileKind};
use crate::ui::screen::Tab;
use crate::ui::test_support::{draw, row_text};

fn select(app: &mut crate::ui::App, kind: FileKind, name: &str) {
    app.file_selection = app
        .files
        .iter()
        .position(|row| row.kind == kind && row.name == name)
        .unwrap_or_else(|| {
            panic!(
                "row {kind:?} {name} missing from {:?}",
                app.files
                    .iter()
                    .map(|row| (row.kind, row.name.clone()))
                    .collect::<Vec<_>>()
            )
        });
}

fn selected(app: &crate::ui::App) -> (FileKind, String) {
    let row = app
        .files
        .get(app.file_selection)
        .expect("a selected Files row");
    (row.kind, row.name.clone())
}

fn click_files_button(app: &mut crate::ui::App, label: &str) {
    let buffer = draw(app, 120, 30);
    for y in 0..30 {
        let row = row_text(&buffer, y);
        if row.contains("New Song") && row.contains("Refresh") {
            let x = row
                .find(label)
                .unwrap_or_else(|| panic!("button {label} in {row}"));
            click(app, x as u16 + 1, y);
            return;
        }
    }
    panic!("Files buttons row was not rendered");
}

fn type_chars(app: &mut crate::ui::App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

#[test]
fn files_renames_song_and_stateless_sfx_with_selection_following() {
    let (directory, mut app, _log) = app();
    seed_song(directory.path(), "Alpha");
    seed_song(directory.path(), "Beta");
    seed_sfx(directory.path(), "Zap");
    seed_sfx(directory.path(), "Zulu");
    files::refresh(&mut app);
    app.open_song_name("Beta");
    app.set_tab(Tab::Files);
    let before = app.song.clone();
    assert!(app.sfx.is_none(), "SFX rename must work with no active SFX");

    // Inactive song rename: open song untouched, selection follows new name.
    select(&mut app, FileKind::Song, "Alpha");
    press(&mut app, KeyCode::F(2));
    match app.dialog.as_ref().expect("rename song prompt") {
        Dialog::Text { title, field, .. } => {
            assert_eq!(title, "Rename song");
            assert_eq!(field.value(), "Alpha");
        }
        other => panic!("expected Rename song, got {other:?}"),
    }
    retype(&mut app, "Gamma");
    assert!(app.dialog.is_none());
    assert!(!song_path(directory.path(), "Alpha").exists());
    assert!(song_path(directory.path(), "Gamma").exists());
    assert_eq!(app.song, before);
    assert_eq!(app.filename(), Some("Beta"));
    assert!(!app.is_dirty());
    assert_eq!(selected(&app), (FileKind::Song, "Gamma".to_owned()));

    // Renaming the open song rebinds it and follows the new row.
    select(&mut app, FileKind::Song, "Beta");
    press(&mut app, KeyCode::F(2));
    retype(&mut app, "Delta");
    assert!(!song_path(directory.path(), "Beta").exists());
    assert!(song_path(directory.path(), "Delta").exists());
    assert_eq!(app.filename(), Some("Delta"));
    assert_eq!(app.song, before);
    assert!(!app.is_dirty());
    assert_eq!(selected(&app), (FileKind::Song, "Delta".to_owned()));

    // Stateless SFX rename in music mode with no active SFX document.
    assert!(app.sfx.is_none());
    select(&mut app, FileKind::Sfx, "Zap");
    press(&mut app, KeyCode::F(2));
    match app.dialog.as_ref().expect("rename SFX prompt") {
        Dialog::Text { title, field, .. } => {
            assert_eq!(title, "Rename SFX");
            assert_eq!(field.value(), "Zap");
        }
        other => panic!("expected Rename SFX, got {other:?}"),
    }
    retype(&mut app, "Whoosh");
    assert!(app.dialog.is_none());
    assert!(!sfx_path(directory.path(), "Zap").exists());
    assert!(sfx_path(directory.path(), "Whoosh").exists());
    assert!(app.sfx.is_none(), "SFX document was never created");
    assert_eq!(selected(&app), (FileKind::Sfx, "Whoosh".to_owned()));
    assert_eq!(app.tab(), Tab::Files);
    assert!(app.status_message().unwrap().contains("Renamed"));
}

#[test]
fn files_sfx_rename_uses_sfx_validation_and_refuses_existing_target_inline() {
    let (directory, mut app, _log) = app();
    seed_sfx(directory.path(), "Alpha");
    seed_sfx(directory.path(), "Beta");
    files::refresh(&mut app);
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Alpha");

    press(&mut app, KeyCode::F(2));
    retype(&mut app, "bad:name");
    match app.dialog.as_ref().expect("inline validation error") {
        Dialog::Text {
            error: Some(message),
            ..
        } => assert!(message.starts_with("sfx name"), "{message}"),
        other => panic!("expected inline error, got {other:?}"),
    }
    assert!(sfx_path(directory.path(), "Alpha").exists());
    press(&mut app, KeyCode::Esc);

    press(&mut app, KeyCode::F(2));
    retype(&mut app, "Beta");
    match app.dialog.as_ref().expect("inline target error") {
        Dialog::Text {
            error: Some(message),
            ..
        } => assert!(message.contains("already exists"), "{message}"),
        other => panic!("expected inline error, got {other:?}"),
    }
    assert!(sfx_path(directory.path(), "Alpha").exists());
    assert!(sfx_path(directory.path(), "Beta").exists());
    assert_eq!(selected(&app), (FileKind::Sfx, "Alpha".to_owned()));
    press(&mut app, KeyCode::Esc);
}

#[test]
fn files_renames_and_deletes_active_sfx_and_inactive_rows_keep_active_state() {
    let (directory, mut app, _log) = app();
    seed_sfx(directory.path(), "Alpha");
    seed_sfx(directory.path(), "Beta");
    files::refresh(&mut app);
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Alpha");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Sfx);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Alpha"));
    press(&mut app, KeyCode::Tab); // Neutral -> Text
    type_chars(&mut app, " e4");
    assert!(app.sfx_dirty());

    // Renaming the open SFX from Files rebinds it and keeps edits/dirty.
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Alpha");
    press(&mut app, KeyCode::F(2));
    retype(&mut app, "Active");
    assert!(!sfx_path(directory.path(), "Alpha").exists());
    assert!(sfx_path(directory.path(), "Active").exists());
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Active"));
    assert!(app.sfx_dirty());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 e4"));
    assert_eq!(app.tab(), Tab::Files);
    assert_eq!(selected(&app), (FileKind::Sfx, "Active".to_owned()));

    // Deleting an inactive SFX updates only the list and selection clamps.
    select(&mut app, FileKind::Sfx, "Beta");
    press(&mut app, KeyCode::Delete);
    match app.dialog.as_ref().expect("delete SFX confirm") {
        Dialog::Confirm { confirm, .. } => {
            assert!(confirm.prompt.contains("Delete SFX Beta"), "{confirm:?}");
        }
        other => panic!("expected delete confirm, got {other:?}"),
    }
    press(&mut app, KeyCode::Enter); // default Cancel
    assert!(sfx_path(directory.path(), "Beta").exists());
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(!sfx_path(directory.path(), "Beta").exists());
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Active"));
    assert!(app.sfx_dirty());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 e4"));
    assert_eq!(selected(&app), (FileKind::Sfx, "Active".to_owned()));
    assert!(app.status_message().unwrap().contains("Deleted SFX Beta"));

    // Deleting the active SFX clears its binding and keeps it open/dirty.
    select(&mut app, FileKind::Sfx, "Active");
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(!sfx_path(directory.path(), "Active").exists());
    assert!(app.files.is_empty());
    assert!(app.sfx.is_some(), "SFX editor stays open in SFX mode");
    assert_eq!(app.sfx.as_ref().unwrap().filename(), None);
    assert!(app.sfx_dirty());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 e4"));
    assert_eq!(app.tab(), Tab::Files, "row action does not switch tabs");
    assert!(app.status_message().unwrap().contains("Deleted SFX Active"));
}

#[test]
fn files_deletes_song_rows_with_binding_rules_and_selection_follow() {
    let (directory, mut app, _log) = app();
    seed_song(directory.path(), "Alpha");
    seed_song(directory.path(), "Beta");
    seed_song(directory.path(), "Gamma");
    files::refresh(&mut app);
    app.open_song_name("Beta");
    app.song.as_mut().unwrap().metadata.title = "Dirty".into();
    app.mark_edited();
    app.set_tab(Tab::Files);
    let before = app.song.clone();
    assert!(app.is_dirty());

    // Delete an inactive row before the selected open file: selection follows
    // Beta by kind + name and the open document stays untouched.
    select(&mut app, FileKind::Song, "Alpha");
    press(&mut app, KeyCode::Delete);
    match app.dialog.as_ref().expect("delete song confirm") {
        Dialog::Confirm { confirm, .. } => {
            assert!(confirm.prompt.contains("Delete song Alpha"), "{confirm:?}");
        }
        other => panic!("expected delete confirm, got {other:?}"),
    }
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(!song_path(directory.path(), "Alpha").exists());
    assert!(song_path(directory.path(), "Beta").exists());
    assert_eq!(app.song, before);
    assert_eq!(app.filename(), Some("Beta"));
    assert!(app.is_dirty());
    assert_eq!(selected(&app), (FileKind::Song, "Beta".to_owned()));

    // Delete another inactive row after Beta: selection follows Beta.
    select(&mut app, FileKind::Song, "Gamma");
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(!song_path(directory.path(), "Gamma").exists());
    assert_eq!(selected(&app), (FileKind::Song, "Beta".to_owned()));

    // Deleting the open song leaves an untitled dirty song open and clamps
    // the selection over the now-empty list.
    select(&mut app, FileKind::Song, "Beta");
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(!song_path(directory.path(), "Beta").exists());
    assert!(app.files.is_empty());
    assert_eq!(app.song, before);
    assert_eq!(app.filename(), None);
    assert!(app.is_dirty());
    assert_eq!(app.file_selection, 0);
}

#[test]
fn files_refresh_button_reloads_both_groups_and_selection_follows() {
    let (directory, mut app, _log) = app();
    seed_song(directory.path(), "Beta");
    seed_song(directory.path(), "Alpha");
    seed_sfx(directory.path(), "Delta");
    seed_sfx(directory.path(), "Gamma");
    files::refresh(&mut app);
    app.set_tab(Tab::Files);
    assert!(
        app.sfx.is_none(),
        "SFX rows refresh statelessly with no active SFX"
    );

    select(&mut app, FileKind::Sfx, "Gamma");
    let previous_index = app.file_selection;
    seed_song(directory.path(), "Aardvark");
    seed_sfx(directory.path(), "Echo");
    seed_sfx(directory.path(), "Omega");
    click_files_button(&mut app, "Refresh");
    assert_eq!(
        selected(&app),
        (FileKind::Sfx, "Gamma".to_owned()),
        "selection follows the same kind + name"
    );
    assert_eq!(
        app.file_selection,
        previous_index + 2,
        "songs and SFX were both reloaded and re-sorted"
    );
    assert!(
        app.files
            .iter()
            .any(|row| row.kind == FileKind::Song && row.name == "Aardvark")
    );
    assert!(
        app.files
            .iter()
            .any(|row| row.kind == FileKind::Sfx && row.name == "Omega")
    );

    // A removed selection clamps to the new length; scrolling keeps it visible.
    let buffer = draw(&mut app, 100, 12);
    let selected_name = app.files[app.file_selection].name.clone();
    let page: String = (0..12).map(|y| row_text(&buffer, y)).collect();
    assert!(
        page.contains(&selected_name),
        "selection stays visible after refresh: {page}"
    );
    std::fs::remove_file(sfx_path(directory.path(), "Gamma")).unwrap();
    press(&mut app, KeyCode::F(5));
    assert_eq!(
        app.file_selection,
        app.files.len() - 1,
        "removed selection clamps old index to the new length"
    );
    assert!(app.file_scroll <= app.file_selection);
    let buffer = draw(&mut app, 100, 12);
    let page: String = (0..12).map(|y| row_text(&buffer, y)).collect();
    let selected_name = app.files[app.file_selection].name.clone();
    assert!(page.contains(&selected_name), "{page}");
}

#[test]
fn files_rename_and_delete_with_no_selection_or_empty_table_are_noops() {
    // Empty table: no dialog and no status change for both keys and buttons.
    let (_directory, mut empty_app, _log) = app();
    empty_app.set_tab(Tab::Files);
    assert!(empty_app.files.is_empty());
    let status_before = empty_app.status_message().map(str::to_owned);
    press(&mut empty_app, KeyCode::F(2));
    press(&mut empty_app, KeyCode::Delete);
    click_files_button(&mut empty_app, "Rename");
    click_files_button(&mut empty_app, "Delete");
    assert!(empty_app.dialog.is_none());
    assert_eq!(empty_app.status_message().map(str::to_owned), status_before);
    press(&mut empty_app, KeyCode::F(5));
    click_files_button(&mut empty_app, "Refresh");
    assert!(empty_app.files.is_empty());
    assert!(empty_app.dialog.is_none());
    assert_eq!(empty_app.status_message().map(str::to_owned), status_before);

    // Non-empty table with an out-of-range selection: still a silent no-op.
    let (directory, mut app, _log) = app();
    seed_song(directory.path(), "Alpha");
    seed_sfx(directory.path(), "Zap");
    files::refresh(&mut app);
    app.set_tab(Tab::Files);
    app.file_selection = app.files.len();
    let status_before = app.status_message().map(str::to_owned);
    press(&mut app, KeyCode::F(2));
    press(&mut app, KeyCode::Delete);
    click_files_button(&mut app, "Rename");
    click_files_button(&mut app, "Delete");
    assert!(app.dialog.is_none());
    assert_eq!(app.status_message().map(str::to_owned), status_before);
    assert_eq!(app.files.len(), 2);
    press(&mut app, KeyCode::F(5));
    assert_eq!(app.files.len(), 2);
    assert!(app.dialog.is_none());
    assert_eq!(app.status_message().map(str::to_owned), status_before);
}

#[test]
fn files_buttons_rename_and_delete_use_the_selected_row() {
    let (directory, mut app, _log) = app();
    seed_sfx(directory.path(), "Gadget");
    files::refresh(&mut app);
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Gadget");

    click_files_button(&mut app, "Rename");
    match app.dialog.as_ref().expect("rename SFX prompt") {
        Dialog::Text {
            title,
            field,
            action,
            ..
        } => {
            assert_eq!(title, "Rename SFX");
            assert_eq!(field.value(), "Gadget");
            assert_eq!(
                action,
                &crate::ui::dialog::TextAction::RenameSfx("Gadget".into())
            );
        }
        other => panic!("expected Rename SFX, got {other:?}"),
    }
    retype(&mut app, "Gizmo");
    assert!(sfx_path(directory.path(), "Gizmo").exists());

    click_files_button(&mut app, "Delete");
    match app.dialog.as_ref().expect("delete SFX confirm") {
        Dialog::Confirm { confirm, .. } => {
            assert!(confirm.prompt.contains("Delete SFX Gizmo"), "{confirm:?}");
        }
        other => panic!("expected delete confirm, got {other:?}"),
    }
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(!sfx_path(directory.path(), "Gizmo").exists());
    assert!(app.files.is_empty());

    // The stateless SFX row path also works for a song button action.
    seed_song(directory.path(), "SongOne");
    press(&mut app, KeyCode::F(5));
    select(&mut app, FileKind::Song, "SongOne");
    click_files_button(&mut app, "Rename");
    retype(&mut app, "SongTwo");
    assert!(song_path(directory.path(), "SongTwo").exists());
    assert_eq!(selected(&app), (FileKind::Song, "SongTwo".to_owned()));
}
