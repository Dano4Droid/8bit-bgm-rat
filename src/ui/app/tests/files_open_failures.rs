//! Ticket 05: failed loads from Files never drop or mutate the active
//! document, scoped state or file binding.

use std::path::Path;

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{press, press_with, seed_song};
use crate::sfx::SfxService;
use crate::storage::song_path;
use crate::ui::dialog::Dialog;
use crate::ui::files::{self, FileKind};
use crate::ui::screen::Tab;
use crate::ui::sfx::SfxFocus;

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

fn select(app: &mut crate::ui::App, kind: FileKind, name: &str) {
    app.file_selection = app
        .files
        .iter()
        .position(|row| row.kind == kind && row.name == name)
        .unwrap_or_else(|| panic!("row {kind:?} {name} missing"));
}

fn write_corrupt_sfx(directory: &Path, name: &str) {
    let folder = directory.join("sfx");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(format!("{name}.bgmrat-sfx")), b"{not json").unwrap();
}

#[test]
fn failed_sfx_load_leaves_active_song_and_sfx_untouched() {
    // Active song: guard Discard runs, load fails, song stays untouched.
    let (directory, mut app, _log) = super::app();
    seed_song(directory.path(), "KeepSong");
    write_corrupt_sfx(directory.path(), "Broken");
    files::refresh(&mut app);
    app.open_song_name("KeepSong");
    app.selected_tone = Some(1);
    app.selected_instrument = Some(2);
    app.arrangement_selection = 7;
    app.library.item = 3;
    app.push_undo();
    app.song.as_mut().unwrap().metadata.title = "Dirty".into();
    app.mark_edited();
    let song_before = app.song.clone();
    let undo_before = app.undo.len();
    assert!(app.is_dirty());
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Broken");
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_none());
    assert_eq!(app.tab(), Tab::Files);
    assert!(app.sfx.is_none());
    assert_eq!(app.song, song_before);
    assert!(app.is_dirty());
    assert_eq!(app.undo.len(), undo_before);
    assert_eq!(app.selected_tone, Some(1));
    assert_eq!(app.selected_instrument, Some(2));
    assert_eq!(app.arrangement_selection, 7);
    assert_eq!(app.library.item, 3);
    assert_eq!(app.files[app.file_selection].name, "Broken");
    assert!(
        app.status_message()
            .is_some_and(|status| status.contains("Broken")),
        "{:?}",
        app.status_message()
    );

    // Active dirty SFX: guard Discard runs, load fails, SFX stays untouched.
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Alpha", "c4");
    write_corrupt_sfx(directory.path(), "Broken");
    files::refresh(&mut app);
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Alpha");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Tab);
    type_chars(&mut app, " e4");
    app.sfx_ui.loop_enabled = true;
    app.sfx_ui.entry_octave = 8;
    assert!(app.sfx_dirty() && app.sfx_ui.focus == SfxFocus::Text);
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Broken");
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Files);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Alpha"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 e4"));
    assert!(app.sfx_dirty());
    assert!(app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 8);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);
    assert_eq!(app.files[app.file_selection].name, "Broken");
    assert!(
        app.status_message()
            .is_some_and(|status| status.contains("Broken")),
        "{:?}",
        app.status_message()
    );

    // Explicit Save in the preceding flow sticks: active SFX is now saved and
    // clean, and a clean failed load still leaves it bound and untouched.
    press_with(&mut app, KeyCode::Char('s'), KeyModifiers::CONTROL);
    assert!(!app.sfx_dirty(), "explicit Save wrote the active SFX");
    assert_eq!(app.status_message(), Some("Saved"));
    select(&mut app, FileKind::Sfx, "Broken");
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_none(), "saved SFX opens without a guard");
    assert_eq!(app.tab(), Tab::Files);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Alpha"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 e4"));
    assert!(!app.sfx_dirty());
    assert!(app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 8);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);
    assert!(
        app.status_message()
            .is_some_and(|status| status.contains("Broken")),
        "{:?}",
        app.status_message()
    );
}

#[test]
fn failed_song_load_leaves_active_sfx_untouched() {
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Alpha", "c4");
    std::fs::write(song_path(directory.path(), "Bad"), b"not json").unwrap();
    files::refresh(&mut app);
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Alpha");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Tab);
    type_chars(&mut app, " e4");
    app.sfx_ui.loop_enabled = true;
    app.sfx_ui.entry_octave = 8;
    assert!(app.sfx_dirty());
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Song, "Bad");
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_none());
    assert_eq!(app.tab(), Tab::Files);
    assert!(app.song.is_none());
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Alpha"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 e4"));
    assert!(app.sfx_dirty());
    assert!(app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 8);
    assert_eq!(app.files[app.file_selection].name, "Bad");
    assert!(
        app.status_message()
            .is_some_and(|status| status.contains("Bad")),
        "{:?}",
        app.status_message()
    );

    // Explicit Save then a clean failed song load keeps the saved SFX bound.
    press_with(&mut app, KeyCode::Char('s'), KeyModifiers::CONTROL);
    assert!(!app.sfx_dirty());
    select(&mut app, FileKind::Song, "Bad");
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_none());
    assert_eq!(app.tab(), Tab::Files);
    assert!(app.song.is_none());
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Alpha"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 e4"));
    assert!(!app.sfx_dirty());
    assert!(app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 8);
    assert!(
        app.status_message()
            .is_some_and(|status| status.contains("Bad")),
        "{:?}",
        app.status_message()
    );
}
