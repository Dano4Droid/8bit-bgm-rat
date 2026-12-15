//! Export failures, transient status messages and save failures.

use std::fs;

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, press, press_with};
use crate::storage::song_path;
use crate::ui::screen::Tab;
use crate::ui::test_support::{draw, row_text};

fn export_path(directory: &std::path::Path) -> std::path::PathBuf {
    directory.join("export").join("music.json")
}

fn sentinel(directory: &std::path::Path) -> Vec<u8> {
    fs::create_dir_all(directory.join("export")).unwrap();
    let bytes = b"{\"previous\":true}\n".to_vec();
    fs::write(export_path(directory), &bytes).unwrap();
    bytes
}

/// A song with one pattern and one arrangement slot.
fn exportable(app: &mut crate::ui::App) {
    app.new_song();
    let song = app.song.as_mut().unwrap();
    song.patterns.push(crate::model::song::Pattern {
        id: 1,
        name: "Pattern 1".to_owned(),
        chord_spans: Vec::new(),
        layout: None,
        origin: None,
        steps: vec![crate::model::step::Step::empty(); crate::model::song::PATTERN_STEPS],
    });
    song.arrangement.push(1);
}

#[test]
fn exporting_with_no_slots_names_the_error_and_keeps_the_previous_file() {
    let (directory, mut app, _log) = app();
    let previous = sentinel(directory.path());
    app.new_song();
    crate::ui::export::export(&mut app);
    assert_eq!(app.status_message(), Some("arrangement has no slots"));
    assert_eq!(fs::read(export_path(directory.path())).unwrap(), previous);
}

#[test]
fn exporting_with_no_patterns_names_the_error_and_keeps_the_previous_file() {
    let (directory, mut app, _log) = app();
    let previous = sentinel(directory.path());
    app.new_song();
    app.song.as_mut().unwrap().arrangement.push(1);
    crate::ui::export::export(&mut app);
    assert_eq!(app.status_message(), Some("pool has no patterns"));
    assert_eq!(fs::read(export_path(directory.path())).unwrap(), previous);
}

#[test]
fn a_failed_export_write_leaves_the_previous_file_byte_identical() {
    let (directory, mut app, _log) = app();
    exportable(&mut app);
    crate::ui::export::export(&mut app);
    let previous = fs::read(export_path(directory.path())).unwrap();

    // A directory at the temporary path makes the write step fail after the summary.
    fs::create_dir_all(directory.path().join("export").join("music.json.tmp")).unwrap();
    app.song.as_mut().unwrap().metadata.title = "Changed".to_owned();
    crate::ui::export::export(&mut app);

    let message = app.status_message().expect("the failure is shown");
    assert!(message.starts_with("export failed:"), "{message}");
    assert_eq!(fs::read(export_path(directory.path())).unwrap(), previous);
}

#[test]
fn an_empty_tone_library_uses_the_compile_no_tone_message() {
    let (directory, mut app, _log) = app();
    let previous = sentinel(directory.path());
    exportable(&mut app);
    app.song.as_mut().unwrap().libraries.tones.clear();
    crate::ui::export::export(&mut app);
    let expected = crate::tracker::compile::CompileError::NoTone.to_string();
    assert_eq!(app.status_message(), Some(expected.as_str()));
    assert_eq!(fs::read(export_path(directory.path())).unwrap(), previous);
}

#[test]
fn a_successful_export_writes_pretty_json_and_then_reports_exported() {
    let (directory, mut app, _log) = app();
    exportable(&mut app);
    crate::ui::export::export(&mut app);
    assert_eq!(app.status_message(), Some("Exported"));
    assert_eq!(app.export_status.as_deref(), Some("Exported"));
    let bytes = fs::read(export_path(directory.path())).unwrap();
    let parsed: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(parsed.is_array(), "the compiled song is a channel array");
    assert_eq!(parsed.as_array().unwrap().len(), 4);

    app.tab = Tab::Export;
    let buffer = draw(&mut app, 100, 30);
    let page: String = (2u16..24).map(|y| row_text(&buffer, y)).collect();
    assert!(page.contains("Last export: Exported"), "{page}");
    assert!(page.contains("Duration"), "{page}");
    assert!(page.contains("Channels"), "{page}");
    assert!(page.contains("Bars"), "{page}");
    assert!(page.contains("Patterns"), "{page}");
}

#[test]
fn transient_messages_show_in_the_tail_and_clear_on_the_next_edit() {
    let (_directory, mut app, _log) = app();
    app.set_status("Copied");
    let buffer = draw(&mut app, 120, 30);
    assert!(row_text(&buffer, 0).contains("Copied"));
    app.mark_edited();
    assert_eq!(app.status_message(), None);
}

#[test]
fn a_failed_save_keeps_the_dirty_prompt_and_the_document() {
    let (directory, mut app, _log) = app();
    app.new_song();
    app.filename = Some("Blocked".to_owned());
    fs::create_dir_all(song_path(directory.path(), "Blocked")).unwrap();
    app.mark_edited();
    let before = app.song.clone();

    press_with(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Left); // Save
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_some(), "the prompt stays open");
    assert!(!app.should_quit());
    assert_eq!(app.song, before);
    assert!(app.is_dirty());
    assert!(app.status_message().is_some(), "the failure is shown");
}

#[test]
fn export_page_requires_an_open_song() {
    let (_directory, mut app, _log) = app();
    app.song = None;
    app.tab = Tab::Export;
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.status_message(), Some("open a song to export"));
}
