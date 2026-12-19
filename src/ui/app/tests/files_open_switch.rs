//! Ticket 05: opening songs and SFX from Files with guards and
//! load-before-commit across mode transitions.

use std::path::Path;

use ratatui::crossterm::event::KeyCode;

use super::{press, seed_sfx, seed_song};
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
        .unwrap_or_else(|| {
            panic!(
                "row {kind:?} {name} not in {:?}",
                app.files
                    .iter()
                    .map(|row| (row.kind, row.name.clone()))
                    .collect::<Vec<_>>()
            )
        });
}

fn header_contains(app: &mut crate::ui::App, needle: &str) -> bool {
    let buffer = draw(app, 120, 30);
    row_text(&buffer, 2).contains(needle)
}

#[test]
fn opening_song_row_in_music_mode_keeps_existing_behavior() {
    let (directory, mut app, _log) = super::app();
    seed_song(directory.path(), "Alpha");
    seed_song(directory.path(), "Beta");
    files::refresh(&mut app);
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Song, "Beta");

    press(&mut app, KeyCode::Enter);

    assert_eq!(app.tab(), Tab::Song);
    assert_eq!(app.filename(), Some("Beta"));
    assert_eq!(app.status_message(), Some("Loaded"));
    assert!(app.sfx.is_none());
    assert!(!app.is_dirty());
}

#[test]
fn opening_song_row_while_sfx_active_guards_then_loads_and_drops_sfx() {
    // Discard path: Cancel stays on Files; Discard loads the song first.
    let (directory, mut app, _log) = super::app();
    seed_song(directory.path(), "SavedSong");
    files::refresh(&mut app);
    app.set_tab(Tab::Files);
    press(&mut app, KeyCode::Char('N'));
    press(&mut app, KeyCode::Tab); // Neutral -> Text
    type_chars(&mut app, "c4");
    assert!(app.save_sfx_to("BoundSfx", None));
    type_chars(&mut app, " d4");
    app.sfx_ui.loop_enabled = true;
    app.sfx_ui.entry_octave = 8;
    assert!(app.sfx_dirty());

    app.set_tab(Tab::Files);
    files::refresh(&mut app);
    select(&mut app, FileKind::Song, "SavedSong");
    let selected = app.file_selection;
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    assert_eq!(app.tab(), Tab::Files);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("BoundSfx"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 d4"));
    assert!(app.sfx_dirty());
    assert!(app.song.is_none());
    assert_eq!(app.file_selection, selected, "selection stays on Files");

    press(&mut app, KeyCode::Esc); // Cancel
    assert!(app.dialog.is_none());
    assert_eq!(app.tab(), Tab::Files);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("BoundSfx"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 d4"));
    assert!(app.sfx_dirty());
    assert!(app.song.is_none());

    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert!(app.sfx.is_none(), "SFX dropped after the song loaded");
    assert_eq!(app.filename(), Some("SavedSong"));
    assert_eq!(app.tab(), Tab::Song);
    assert!(!app.is_dirty());
    assert_eq!(app.status_message(), Some("Loaded"));
    assert!(!app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 4);
    app.set_tab(Tab::Sfx);
    assert_eq!(app.tab(), Tab::Song, "SFX is greyed again in music mode");
    assert_eq!(app.status_message(), Some("Open or create an SFX in Files"));
    app.set_tab(Tab::Library);
    assert_eq!(app.tab(), Tab::Library, "music tabs are enabled again");

    // Save path: the dirty SFX is saved before the song replaces it.
    let (directory, mut app, _log) = super::app();
    seed_song(directory.path(), "SavedSong");
    files::refresh(&mut app);
    app.set_tab(Tab::Files);
    press(&mut app, KeyCode::Char('N'));
    press(&mut app, KeyCode::Tab);
    type_chars(&mut app, "c4");
    assert!(app.save_sfx_to("Bound", None));
    type_chars(&mut app, " e4");
    assert!(app.sfx_dirty());
    app.set_tab(Tab::Files);
    files::refresh(&mut app);
    select(&mut app, FileKind::Song, "SavedSong");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Left); // Save
    press(&mut app, KeyCode::Enter);
    assert!(app.sfx.is_none());
    assert_eq!(app.filename(), Some("SavedSong"));
    assert_eq!(app.tab(), Tab::Song);
    let saved = SfxService::open(directory.path(), "Bound").unwrap();
    assert_eq!(saved.voice(0), Some("c4 e4"));
}

#[test]
fn opening_sfx_row_while_song_active_guards_and_enters_sfx_neutral() {
    // Clean song: opens immediately into Neutral focus.
    let (directory, mut app, _log) = super::app();
    seed_song(directory.path(), "Clean");
    seed_sfx(directory.path(), "Zap");
    files::refresh(&mut app);
    app.open_song_name("Clean");
    app.selected_tone = Some(0);
    app.selected_instrument = Some(0);
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Zap");

    press(&mut app, KeyCode::Enter);

    assert!(app.dialog.is_none(), "clean song opens without a prompt");
    assert_eq!(app.tab(), Tab::Sfx);
    assert!(app.song.is_none());
    assert!(app.tracker.is_none());
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Zap"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    assert!(header_contains(&mut app, "focus neutral"));
    assert_eq!(app.status_message(), Some("Loaded Zap"));
    assert!(app.selected_tone.is_none() && app.selected_instrument.is_none());

    // Dirty song: Cancel stays on Files, Discard loads the SFX and drops the
    // song plus its scoped state.
    let (directory, mut app, _log) = super::app();
    seed_song(directory.path(), "KeepSong");
    seed_sfx(directory.path(), "Zap");
    files::refresh(&mut app);
    app.open_song_name("KeepSong");
    app.selected_tone = Some(1);
    app.selected_instrument = Some(2);
    app.arrangement_selection = 7;
    app.library.item = 3;
    app.push_undo();
    app.song.as_mut().unwrap().metadata.title = "Dirty".into();
    app.mark_edited();
    assert!(app.is_dirty());
    let song_before = app.song.clone();
    let undo_before = app.undo.len();
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Zap");
    let selected = app.file_selection;
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    assert_eq!(app.tab(), Tab::Files);
    assert_eq!(app.song, song_before);
    assert!(app.sfx.is_none());
    assert_eq!(app.file_selection, selected);
    press(&mut app, KeyCode::Esc); // Cancel
    assert!(app.dialog.is_none());
    assert_eq!(app.tab(), Tab::Files);
    assert_eq!(app.song, song_before);
    assert!(app.is_dirty());
    assert_eq!(app.undo.len(), undo_before);
    assert_eq!(app.arrangement_selection, 7);
    assert_eq!(app.library.item, 3);
    assert!(app.sfx.is_none());

    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Sfx);
    assert!(app.song.is_none());
    assert!(app.undo.is_empty());
    assert!(app.selected_tone.is_none() && app.selected_instrument.is_none());
    assert_eq!(app.arrangement_selection, 0);
    assert_eq!(app.library.item, 0);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Zap"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    assert!(header_contains(&mut app, "focus neutral"));
    assert_eq!(app.status_message(), Some("Loaded Zap"));

    // Dirty song Save: writes the song to its bound name before entering SFX.
    let (directory, mut app, _log) = super::app();
    seed_song(directory.path(), "Keep");
    seed_sfx(directory.path(), "Zap");
    files::refresh(&mut app);
    app.open_song_name("Keep");
    app.song.as_mut().unwrap().metadata.title = "Edited".into();
    app.mark_edited();
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Zap");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Left); // Save
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Sfx);
    assert!(app.song.is_none());
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Zap"));
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    let saved = load_song(&song_path(directory.path(), "Keep")).unwrap();
    assert_eq!(saved.metadata.title, "Edited");
}

#[test]
fn opening_other_sfx_while_sfx_active_guards_and_swaps_in_neutral() {
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Alpha", "c4");
    save_sfx(directory.path(), "Beta", "d4");
    files::refresh(&mut app);
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Alpha");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Sfx);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    press(&mut app, KeyCode::Tab); // Neutral -> Text
    type_chars(&mut app, " e4");
    app.sfx_ui.loop_enabled = true;
    app.sfx_ui.entry_octave = 8;
    assert!(app.sfx_dirty());

    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Beta");
    let selected = app.file_selection;
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    assert_eq!(app.tab(), Tab::Files);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Alpha"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 e4"));
    assert!(app.sfx_dirty());
    assert_eq!(app.file_selection, selected);

    press(&mut app, KeyCode::Esc); // Cancel
    assert!(app.dialog.is_none());
    assert_eq!(app.tab(), Tab::Files);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Alpha"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 e4"));
    assert!(app.sfx_dirty());
    assert!(app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 8);

    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Sfx);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    assert!(header_contains(&mut app, "focus neutral"));
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Beta"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("d4"));
    assert!(!app.sfx_dirty());
    assert!(!app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 4);
    assert_eq!(app.status_message(), Some("Loaded Beta"));

    // Clean swap switches immediately and still lands Neutral.
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Alpha");
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_none());
    assert_eq!(app.tab(), Tab::Sfx);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Alpha"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));

    // Save path: dirty active SFX is saved before the swap.
    press(&mut app, KeyCode::Tab);
    type_chars(&mut app, " g4");
    assert!(app.sfx_dirty());
    app.set_tab(Tab::Files);
    select(&mut app, FileKind::Sfx, "Beta");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Left); // Save
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Sfx);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Beta"));
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    let saved = SfxService::open(directory.path(), "Alpha").unwrap();
    assert_eq!(saved.voice(0), Some("c4 g4"));
}
