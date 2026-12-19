//! Bracketed-paste routing at the app shell seam.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, open_song_target, open_tracker, paste, press, press_with, seed_song, select_row};
use crate::model::tone::TONE_TIME_MAX;
use crate::storage::song_path;
use crate::ui::chat::ChatFocus;
use crate::ui::dialog::{Dialog, Intent};
use crate::ui::generator::Row;
use crate::ui::library::{self, LibraryFocus, Page};
use crate::ui::screen::Tab;

#[test]
fn pasting_into_chat_input_and_session_box_edits_the_focused_text() {
    let (_directory, mut app, handle) = super::chat::enabled_app();

    press(&mut app, KeyCode::Char('a'));
    press(&mut app, KeyCode::Char('b'));
    press(&mut app, KeyCode::Left);
    paste(&mut app, "X?[Y]\n");
    assert_eq!(app.chat.input.value(), "aX?[Y]b");
    assert!(!app.help_open, "? is typed text");
    assert_eq!(app.tab(), Tab::Chat, "brackets are typed text");

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::SessionId);
    press(&mut app, KeyCode::Home);
    for _ in 0..90 {
        press(&mut app, KeyCode::Delete);
    }
    paste(&mut app, super::chat_session_box::SESSION_BETA);
    assert_eq!(
        app.chat.session_id_input.value(),
        super::chat_session_box::SESSION_BETA
    );

    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::Input);
    press(&mut app, KeyCode::Enter);
    assert_eq!(handle.borrow().prompts, ["aX?[Y]b"]);
    assert_eq!(
        handle.borrow().argvs[0][5],
        super::chat_session_box::SESSION_BETA
    );

    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::Transcript);
    paste(&mut app, "ignored");
    assert_eq!(app.chat.input.value(), "");
}

#[test]
fn pasting_in_chat_neutral_is_ignored() {
    let (_directory, mut app, _handle) = super::chat::enabled_app();
    app.set_tab(Tab::Files);
    app.set_tab(Tab::Chat);
    assert_eq!(app.chat.focus, ChatFocus::Neutral);
    paste(&mut app, "ignored-neutral");
    assert_eq!(app.chat.input.value(), "", "Neutral ignores paste");
    assert_eq!(app.chat.session_id_input.value().len(), 36);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::Input);
    paste(&mut app, "accepted");
    assert_eq!(app.chat.input.value(), "accepted");
}

#[test]
fn pasting_into_save_as_dialog_inserts_free_text_and_filters_controls() {
    let (directory, mut app, _log) = app();
    press_with(&mut app, KeyCode::Char('s'), KeyModifiers::CONTROL);
    match app.dialog.as_ref().expect("save-as prompt opens") {
        Dialog::Text { title, .. } => assert_eq!(title, "Save song as"),
        other => panic!("expected text dialog, got {other:?}"),
    }

    paste(&mut app, "My\n Song.txt");
    match app.dialog.as_ref().expect("dialog stays open") {
        Dialog::Text { field, .. } => assert_eq!(field.value(), "My Song.txt"),
        other => panic!("expected text dialog, got {other:?}"),
    }

    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_none(), "Enter commits the pasted name");
    assert_eq!(app.filename(), Some("My Song.txt"));
    assert!(song_path(directory.path(), "My Song.txt").exists());
}

#[test]
fn pasting_into_rename_song_dialog_filters_to_the_name_charset() {
    let (directory, mut app, _log) = app();
    seed_song(directory.path(), "Old");
    crate::ui::files::refresh(&mut app);
    app.tab = Tab::Files;
    app.file_selection = app
        .files
        .iter()
        .position(|row| row.name == "Old")
        .expect("seeded song row");

    press(&mut app, KeyCode::F(2));
    press(&mut app, KeyCode::Home);
    for _ in 0..20 {
        press(&mut app, KeyCode::Delete);
    }
    paste(&mut app, "New! Song_2\n");
    match app.dialog.as_ref().expect("rename prompt opens") {
        Dialog::Text { field, .. } => assert_eq!(field.value(), "New Song_2"),
        other => panic!("expected text dialog, got {other:?}"),
    }

    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_none());
    assert!(song_path(directory.path(), "New Song_2").exists());
    assert!(!song_path(directory.path(), "Old").exists());
}

#[test]
fn pasting_into_the_library_name_editor_uses_the_name_charset() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.set_tab(Tab::Library);
    library::show_page(&mut app, Page::Tones);
    app.library.focus = LibraryFocus::Editor;
    app.library.item = 0;
    app.library.row = 0;
    let original = app.song.as_ref().unwrap().libraries.tones[0].name.clone();

    paste(&mut app, " X!Y_2");
    let expected = format!("{original} XY_2");
    assert_eq!(app.song.as_ref().unwrap().libraries.tones[0].name, expected);
    assert!(app.is_dirty());
}

#[test]
fn pasting_into_library_numeric_rows_filters_to_digits_and_clamps() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.set_tab(Tab::Library);
    library::show_page(&mut app, Page::Tones);
    app.library.focus = LibraryFocus::Editor;
    app.library.item = 0;
    app.library.row = 2;
    app.library.numstock = 0;

    paste(&mut app, "1a2");
    assert_eq!(app.song.as_ref().unwrap().libraries.tones[0].attack, 12);

    app.library.row = 3;
    app.library.numstock = 0;
    paste(&mut app, "999");
    assert_eq!(
        app.song.as_ref().unwrap().libraries.tones[0].decay,
        TONE_TIME_MAX
    );
}

#[test]
fn pasting_into_chords_bars_edits_it_but_pasting_the_entry_table_is_ignored() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.set_tab(Tab::Library);
    library::show_page(&mut app, Page::Chords);
    app.library.focus = LibraryFocus::Editor;
    app.library.item = 0;
    app.library.row = 1;
    app.library.column = 0;

    paste(&mut app, "1x2");
    assert_eq!(app.library.bars_draft, Some(12));
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.song.as_ref().unwrap().libraries.chords[0].bars, 12);

    let (item, entry) = app
        .song
        .as_ref()
        .unwrap()
        .libraries
        .chords
        .iter()
        .enumerate()
        .find_map(|(item, chord)| {
            chord
                .entries
                .iter()
                .position(|entry| entry.notes.is_some())
                .map(|entry| (item, entry))
        })
        .expect("a built-in chord with a mask entry");
    let before = app.song.as_ref().unwrap().libraries.chords[item].clone();
    app.library.item = item;
    app.library.row = 2;
    app.library.entry = entry;
    app.library.column = 2;

    paste(&mut app, "1239rR");
    assert_eq!(
        app.song.as_ref().unwrap().libraries.chords[item],
        before,
        "the entry/mask table ignores paste"
    );
}

#[test]
fn pasting_into_generator_numeric_row_keeps_existing_digit_and_clamp_rules() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);
    select_row(&mut app, Row::Bars);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        app.generator.as_ref().unwrap().form.generator.bars,
        0,
        "Backspace zeroes the row"
    );

    paste(&mut app, "1a2");
    assert_eq!(app.generator.as_ref().unwrap().form.generator.bars, 12);
    paste(&mut app, "999");
    assert_eq!(app.generator.as_ref().unwrap().form.generator.bars, 256);
}

#[test]
fn pasting_into_tracker_tone_editor_filters_by_its_row() {
    let (_directory, mut app, _log) = app();
    let _id = open_tracker(&mut app);
    press(&mut app, KeyCode::Tab);
    assert!(app.tracker.as_ref().unwrap().tone.editing);
    let tone_id = app.tracker.as_ref().unwrap().tone.tone_id;
    let original = app
        .song
        .as_ref()
        .unwrap()
        .libraries
        .tones
        .iter()
        .find(|tone| tone.id == tone_id)
        .unwrap()
        .name
        .clone();

    app.tracker.as_mut().unwrap().tone.row = 0;
    paste(&mut app, "!ab_2");
    let tone = app
        .song
        .as_ref()
        .unwrap()
        .libraries
        .tones
        .iter()
        .find(|tone| tone.id == tone_id)
        .unwrap();
    assert_eq!(tone.name, format!("{original}ab_2"));

    app.tracker.as_mut().unwrap().tone.row = 2;
    app.tracker.as_mut().unwrap().tone.numstock = 0;
    paste(&mut app, "1a2");
    let tone = app
        .song
        .as_ref()
        .unwrap()
        .libraries
        .tones
        .iter()
        .find(|tone| tone.id == tone_id)
        .unwrap();
    assert_eq!(tone.attack, 12);
}

#[test]
fn pasting_into_non_text_surfaces_leaves_behavior_unchanged() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.set_tab(Tab::Song);
    let before = app.song.clone();
    assert!(!app.is_dirty());

    paste(&mut app, "c d e f ? [ ]");
    assert_eq!(app.song, before, "Song grid ignores paste");
    assert!(!app.is_dirty());
    assert!(!app.help_open);
    assert_eq!(app.tab(), Tab::Song);

    app.warnings_open = true;
    paste(&mut app, "still ignored");
    assert_eq!(
        app.song, before,
        "Warnings popup leaves Song paste unchanged"
    );
    app.warnings_open = false;

    app.dialog = Some(Dialog::dirty(Intent::Quit));
    paste(&mut app, "anything");
    assert!(matches!(
        app.dialog,
        Some(Dialog::Dirty {
            intent: Intent::Quit,
            ..
        })
    ));
    assert!(!app.should_quit());
}

#[test]
fn stale_warnings_open_flag_does_not_block_paste_on_other_tabs() {
    let (_directory, mut app, _handle) = super::chat::enabled_app();
    app.warnings_open = true;
    paste(&mut app, "still pastes");
    assert_eq!(app.chat.input.value(), "still pastes");
}
