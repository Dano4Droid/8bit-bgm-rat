//! Ticket 05: New Song / New SFX / Ctrl+N, Files no-op Open, Save / Save As
//! on the active document, list refresh and the active-SFX status line.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{click, press, press_with, seed_sfx, seed_song, type_text};
use crate::sfx::SfxService;
use crate::storage::{load_song, song_path};
use crate::ui::dialog::Dialog;
use crate::ui::files::{self, FileKind};
use crate::ui::screen::Tab;
use crate::ui::sfx::SfxFocus;
use crate::ui::test_support::{draw, row_text};

fn type_chars(app: &mut crate::ui::App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

fn select(app: &mut crate::ui::App, kind: FileKind, name: &str) {
    app.file_selection = app
        .files
        .iter()
        .position(|row| row.kind == kind && row.name == name)
        .unwrap_or_else(|| panic!("row {kind:?} {name} missing"));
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

fn header_contains(app: &mut crate::ui::App, needle: &str) -> bool {
    let buffer = draw(app, 120, 30);
    row_text(&buffer, 2).contains(needle)
}

#[test]
fn new_song_and_ctrl_n_guard_and_land_on_song_tab() {
    // `n` on Files while an SFX is active runs the dirty-SFX guard and drops
    // the SFX only after Save/Discard; Cancel stays on Files untouched.
    let (directory, mut app, _log) = super::app();
    seed_song(directory.path(), "Existing");
    files::refresh(&mut app);
    app.set_tab(Tab::Files);
    press(&mut app, KeyCode::Char('N'));
    press(&mut app, KeyCode::Tab); // Neutral -> Text
    type_chars(&mut app, "c4");
    app.sfx_ui.loop_enabled = true;
    app.sfx_ui.entry_octave = 8;
    assert!(app.sfx_dirty());
    app.set_tab(Tab::Files);

    press(&mut app, KeyCode::Char('n'));
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    assert_eq!(app.tab(), Tab::Files);
    assert!(app.sfx.is_some() && app.sfx_dirty());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    press(&mut app, KeyCode::Esc); // Cancel
    assert!(app.dialog.is_none());
    assert_eq!(app.tab(), Tab::Files);
    assert!(app.sfx.is_some() && app.sfx_dirty());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    assert!(app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 8);

    press(&mut app, KeyCode::Char('n'));
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert!(app.sfx.is_none(), "SFX dropped");
    assert_eq!(app.tab(), Tab::Song);
    assert!(app.song.is_some());
    assert_eq!(app.filename(), None);
    assert!(!app.is_dirty());
    assert!(app.song.as_ref().unwrap().patterns.is_empty());
    assert!(!app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 4);
    assert_eq!(app.status_message(), None);
    assert!(
        app.files.iter().any(|row| row.name == "Existing"),
        "Files list refreshed after New Song"
    );
    app.set_tab(Tab::Library);
    assert_eq!(app.tab(), Tab::Library, "music tabs are enabled again");

    // Ctrl+N in music mode from another music tab guards the dirty song and
    // Cancel keeps the originating tab and document.
    let (directory, mut app, _log) = super::app();
    seed_song(directory.path(), "Keep");
    files::refresh(&mut app);
    app.open_song_name("Keep");
    app.song.as_mut().unwrap().metadata.title = "Dirty".into();
    app.mark_edited();
    app.set_tab(Tab::Library);
    let song_before = app.song.clone();
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    assert_eq!(app.tab(), Tab::Library);
    assert_eq!(app.song, song_before);
    assert!(app.is_dirty());
    press(&mut app, KeyCode::Esc); // Cancel
    assert!(app.dialog.is_none());
    assert_eq!(app.tab(), Tab::Library);
    assert_eq!(app.song, song_before);
    assert!(app.is_dirty());

    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Song);
    assert_eq!(app.filename(), None);
    assert!(!app.is_dirty());
    assert!(app.sfx.is_none());
}

#[test]
fn new_sfx_and_ctrl_n_guard_and_start_neutral() {
    let (directory, mut app, _log) = super::app();
    seed_sfx(directory.path(), "Alpha");
    files::refresh(&mut app);
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Alpha");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Sfx);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);

    press(&mut app, KeyCode::Tab); // Text
    type_chars(&mut app, " e4");
    app.sfx_ui.loop_enabled = true;
    app.sfx_ui.entry_octave = 8;
    assert!(app.sfx_dirty());

    // Ctrl+N on the SFX tab guards the dirty SFX; Cancel stays on SFX.
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    assert_eq!(app.tab(), Tab::Sfx);
    assert!(app.sfx_dirty());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 e4"));
    press(&mut app, KeyCode::Esc); // Cancel
    assert!(app.dialog.is_none());
    assert_eq!(app.tab(), Tab::Sfx);
    assert!(app.sfx_dirty());
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Alpha"));
    assert!(app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 8);

    // Discard replaces it with a new untitled SFX in Neutral focus.
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Sfx);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    assert!(header_contains(&mut app, "focus neutral"));
    assert_eq!(app.sfx.as_ref().unwrap().filename(), None);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));
    assert!(!app.sfx_dirty());
    assert!(!app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 4);

    // `N` on Files while an SFX is active guards it; Cancel stays on Files.
    press(&mut app, KeyCode::Tab);
    type_chars(&mut app, "d4");
    app.sfx_ui.loop_enabled = true;
    app.sfx_ui.entry_octave = 8;
    assert!(app.sfx_dirty());
    app.set_tab(Tab::Files);
    press(&mut app, KeyCode::Char('N'));
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    assert_eq!(app.tab(), Tab::Files);
    assert!(app.sfx_dirty());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("d4"));
    press(&mut app, KeyCode::Esc); // Cancel
    assert!(app.dialog.is_none());
    assert_eq!(app.tab(), Tab::Files);
    assert!(app.sfx_dirty());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("d4"));
    assert!(app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 8);

    press(&mut app, KeyCode::Char('N'));
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Sfx);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    assert!(header_contains(&mut app, "focus neutral"));
    assert_eq!(app.sfx.as_ref().unwrap().filename(), None);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));
    assert!(!app.sfx_dirty());
    assert!(!app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 4);
}

#[test]
fn open_without_selection_or_on_empty_table_is_a_noop() {
    let (_directory, mut app, _log) = super::app();
    app.set_tab(Tab::Files);
    assert!(app.files.is_empty());
    let song_before = app.song.clone();
    let status_before = app.status_message().map(str::to_owned);
    press(&mut app, KeyCode::Enter);
    click_files_button(&mut app, "Open");
    assert_eq!(app.tab(), Tab::Files);
    assert!(app.dialog.is_none());
    assert!(app.sfx.is_none());
    assert_eq!(app.song, song_before);
    assert_eq!(app.status_message().map(str::to_owned), status_before);

    let (directory, mut app, _log) = super::app();
    seed_song(directory.path(), "Alpha");
    files::refresh(&mut app);
    app.set_tab(Tab::Files);
    app.file_selection = app.files.len();
    let song_before = app.song.clone();
    let status_before = app.status_message().map(str::to_owned);
    press(&mut app, KeyCode::Enter);
    click_files_button(&mut app, "Open");
    assert_eq!(app.tab(), Tab::Files);
    assert!(app.dialog.is_none());
    assert!(app.sfx.is_none());
    assert_eq!(app.song, song_before);
    assert_eq!(app.status_message().map(str::to_owned), status_before);
}

#[test]
fn files_save_and_save_as_buttons_act_on_the_active_document() {
    // Music mode: Save writes the bound song and refreshes the list; Save As
    // opens the song prompt.
    let (directory, mut app, _log) = super::app();
    app.new_song();
    app.song.as_mut().unwrap().metadata.title = "Original".into();
    assert!(app.save_to("SongOne", None));
    app.song.as_mut().unwrap().metadata.title = "Updated".into();
    app.mark_edited();
    app.set_tab(Tab::Files);
    click_files_button(&mut app, "Save");
    assert!(!app.is_dirty());
    assert_eq!(app.status_message(), Some("Saved"));
    let saved = load_song(&song_path(directory.path(), "SongOne")).unwrap();
    assert_eq!(saved.metadata.title, "Updated");
    assert!(
        app.files
            .iter()
            .any(|row| row.kind == FileKind::Song && row.name == "SongOne"),
        "Save refreshed the Files list"
    );
    click_files_button(&mut app, "Save As");
    match app.dialog.as_ref().expect("Save As prompt") {
        Dialog::Text { title, .. } => assert_eq!(title, "Save song as"),
        other => panic!("expected Save song as, got {other:?}"),
    }
    press(&mut app, KeyCode::Esc);

    // SFX active: Save and Save As act on the active SFX, never the dropped
    // song.
    let (directory, mut app, _log) = super::app();
    app.set_tab(Tab::Files);
    press(&mut app, KeyCode::Char('N'));
    press(&mut app, KeyCode::Tab);
    type_chars(&mut app, "c4");
    app.set_tab(Tab::Files);
    click_files_button(&mut app, "Save");
    match app.dialog.as_ref().expect("untitled SFX Save prompt") {
        Dialog::Text { title, .. } => assert_eq!(title, "Save SFX as"),
        other => panic!("expected Save SFX as, got {other:?}"),
    }
    press(&mut app, KeyCode::Esc);

    click_files_button(&mut app, "Save As");
    match app.dialog.as_ref().expect("SFX Save As prompt") {
        Dialog::Text { title, .. } => assert_eq!(title, "Save SFX as"),
        other => panic!("expected Save SFX as, got {other:?}"),
    }
    type_text(&mut app, "FxOne");
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("FxOne"));
    assert!(!app.sfx_dirty());
    assert_eq!(app.status_message(), Some("Saved"));
    assert!(
        app.files
            .iter()
            .any(|row| row.kind == FileKind::Sfx && row.name == "FxOne"),
        "Save As refreshed the Files list"
    );

    app.set_tab(Tab::Sfx);
    type_chars(&mut app, " d4");
    assert!(app.sfx_dirty());
    app.set_tab(Tab::Files);
    click_files_button(&mut app, "Save");
    assert!(!app.sfx_dirty());
    assert_eq!(app.status_message(), Some("Saved"));
    let saved = SfxService::open(directory.path(), "FxOne").unwrap();
    assert_eq!(saved.voice(0), Some("c4 d4"));
}

#[test]
fn files_list_refreshes_after_mutations_and_status_tracks_active_sfx() {
    let (directory, mut app, _log) = super::app();
    app.set_tab(Tab::Files);
    assert!(app.files.is_empty());
    seed_song(directory.path(), "External");
    click_files_button(&mut app, "Save");
    type_text(&mut app, "Mine");
    assert!(app.files.iter().any(|row| row.name == "External"));
    assert!(
        app.files
            .iter()
            .any(|row| row.kind == FileKind::Song && row.name == "Mine"),
        "Save refreshed the list with both files"
    );

    seed_song(directory.path(), "Another");
    press(&mut app, KeyCode::Char('n'));
    assert_eq!(app.tab(), Tab::Song);
    assert!(
        app.files.iter().any(|row| row.name == "Another"),
        "New Song refreshed the list"
    );

    app.set_tab(Tab::Files);
    seed_song(directory.path(), "EvenLater");
    select(&mut app, FileKind::Song, "Mine");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Song);
    assert_eq!(app.filename(), Some("Mine"));
    assert!(
        app.files.iter().any(|row| row.name == "EvenLater"),
        "Open refreshed the list"
    );

    seed_sfx(directory.path(), "Alpha");
    app.set_tab(Tab::Files);
    seed_sfx(directory.path(), "Fresh");
    select(&mut app, FileKind::Sfx, "Alpha");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Sfx);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Alpha"));
    assert!(
        app.files.iter().any(|row| row.name == "Fresh"),
        "Open SFX refreshed the list"
    );

    press(&mut app, KeyCode::Tab);
    type_chars(&mut app, " e4");
    assert!(app.sfx_dirty());
    app.set_tab(Tab::Files);
    let buffer = draw(&mut app, 120, 30);
    let status = row_text(&buffer, 0);
    assert!(status.contains("Alpha.bgmrat-sfx*"), "{status}");
    assert!(status.contains("SFX"), "{status}");
    assert!(status.contains("valid"), "{status}");
}
