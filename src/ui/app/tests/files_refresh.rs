//! Ticket 06: Files refresh reloads both kinds and no-selection actions.

use ratatui::crossterm::event::KeyCode;

use super::{app, click, press, seed_sfx, seed_song};
use crate::sfx::storage::sfx_path;
use crate::ui::files::{self, FileKind};
use crate::ui::screen::Tab;
use crate::ui::test_support::{draw, row_text};

fn select(app: &mut crate::ui::App, kind: FileKind, name: &str) {
    app.file_selection = app
        .files
        .iter()
        .position(|row| row.kind == kind && row.name == name)
        .unwrap_or_else(|| panic!("row {kind:?} {name} missing"));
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
