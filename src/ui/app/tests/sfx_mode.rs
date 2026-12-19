//! SFX single-document mode transitions, guards and mode lock at the App seam.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app_with_position, click, open_tracker, press, press_with, seed_song, type_text};
use crate::audio::StepPosition;
use crate::sfx::SfxService;
use crate::storage::load_song;
use crate::ui::dialog::Dialog;
use crate::ui::screen::Tab;
use crate::ui::test_support::{Call, FakeChatRunner, draw, row_text};

fn enter_sfx(app: &mut crate::ui::App) {
    super::enter_sfx(app);
}

fn save_sfx(directory: &std::path::Path, name: &str, text: &str) {
    let mut service = SfxService::new(directory);
    service.set_voice_text(0, text.to_owned()).unwrap();
    service.save_as(name, true).unwrap();
}

fn type_chars(app: &mut crate::ui::App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

#[test]
fn entering_sfx_from_a_clean_song_drops_the_song_and_song_scoped_state() {
    let (directory, mut app, calls, position) = app_with_position();
    let _id = open_tracker(&mut app);
    assert!(app.tracker.is_some());
    app.song.as_mut().unwrap().metadata.title = "Keep".to_owned();
    app.filename = Some("Saved".to_owned());
    app.mark_edited();
    app.dirty = false;
    app.selected_tone = Some(0);
    app.selected_instrument = Some(0);
    app.chat
        .push_entry(crate::ui::chat::state::LineKind::Error, "old");
    app.chat.bound_filename = Some("Saved".to_owned());
    let (runner, chat) = FakeChatRunner::new();
    app.chat_runner = Box::new(runner);
    *position.borrow_mut() = Some(StepPosition { slot: 0, step: 0 });
    app.playing = crate::ui::playback::PlaybackKind::Tracker;

    app.set_tab(Tab::Files);
    app.request_new_sfx_from_files();

    assert_eq!(app.tab(), Tab::Sfx);
    assert!(app.dialog.is_none(), "clean song switches without prompt");
    assert!(app.song.is_none(), "song dropped");
    assert!(app.song().is_none());
    assert!(app.tracker.is_none(), "tracker dropped");
    assert_eq!(app.filename(), None, "no song filename leaks");
    assert!(!app.is_dirty(), "new SFX starts clean");
    assert!(
        app.undo.is_empty() && app.redo.is_empty(),
        "music undo dropped"
    );
    assert!(app.generator.is_none());
    assert!(app.selected_tone.is_none() && app.selected_instrument.is_none());
    assert!(app.library.item == 0, "library selection reset");
    assert!(app.playing == crate::ui::playback::PlaybackKind::Stopped);
    assert_eq!(app.audio.position(), None, "music transport stopped");
    assert!(
        calls.borrow().iter().any(|call| matches!(call, Call::Stop)),
        "pending music transport stopped: {:?}",
        calls.borrow()
    );
    assert!(chat.borrow().stops >= 1, "chat runner stopped");
    assert!(app.chat.entries.is_empty(), "fresh chat transcript");
    assert_eq!(app.chat.bound_filename, None);
    let sfx = app.sfx.as_ref().unwrap();
    assert_eq!(sfx.voice_count(), 1);
    assert_eq!(sfx.voice(0), Some(""));
    assert_eq!(sfx.filename(), None);
    assert!(!app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 4);
    assert_eq!(
        directory.path().join("sfx").exists(),
        false,
        "no file written"
    );
}

#[test]
fn entering_sfx_with_a_dirty_song_runs_save_discard_cancel() {
    // Cancel stays on Files with the song unchanged.
    let (_directory, mut app, _log) = super::app();
    app.new_song();
    assert!(app.save_to("SongA", None));
    app.song.as_mut().unwrap().metadata.title = "Dirty".to_owned();
    app.mark_edited();
    app.set_tab(Tab::Files);
    press(&mut app, KeyCode::Char('N'));
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    assert_eq!(app.tab(), Tab::Files);
    assert!(app.sfx.is_none());
    assert!(app.song.is_some());
    press(&mut app, KeyCode::Enter); // starts on Cancel
    assert!(app.dialog.is_none());
    assert_eq!(app.tab(), Tab::Files);
    assert!(app.sfx.is_none());
    assert!(app.is_dirty(), "dirty song untouched");

    // Discard drops the song without saving.
    press(&mut app, KeyCode::Char('N'));
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert!(app.sfx.is_some());
    assert_eq!(app.tab(), Tab::Sfx);

    // Save writes the dirty song first, then enters SFX.
    let (_directory, mut app, _log) = super::app();
    app.new_song();
    assert!(app.save_to("SongB", None));
    app.song.as_mut().unwrap().metadata.title = "Saved Title".to_owned();
    app.mark_edited();
    app.set_tab(Tab::Files);
    press(&mut app, KeyCode::Char('N'));
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Left); // Save
    press(&mut app, KeyCode::Enter);
    assert!(app.sfx.is_some(), "saved then switched to SFX");
    assert_eq!(app.tab(), Tab::Sfx);
    assert!(app.song.is_none());
}

#[test]
fn entering_sfx_with_an_untitled_dirty_song_saves_it_first() {
    let (directory, mut app, _log) = super::app();
    app.new_song();
    app.song.as_mut().unwrap().metadata.title = "Untitled".to_owned();
    app.mark_edited();
    app.set_tab(Tab::Files);
    press(&mut app, KeyCode::Char('N'));
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Left); // Save -> Save As prompt
    press(&mut app, KeyCode::Enter);
    match app.dialog.as_ref().expect("Save As prompt") {
        Dialog::Text { title, .. } => assert_eq!(title, "Save song as"),
        other => panic!("expected text dialog, got {other:?}"),
    }
    type_text(&mut app, "FreshSong");
    assert!(app.sfx.is_some(), "switched after save-as");
    let song = load_song(&directory.path().join("FreshSong.bgmrat")).unwrap();
    assert_eq!(song.metadata.title, "Untitled");
}

#[test]
fn music_tabs_clicks_and_shortcuts_are_blocked_with_the_close_message() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    for tab in [Tab::Configs, Tab::Song, Tab::Library, Tab::Export] {
        app.set_tab(tab);
        assert_eq!(app.tab(), Tab::Sfx, "{tab:?} blocked");
        assert_eq!(app.status_message(), Some("Close SFX to return to music"));
    }
    #[cfg(windows)]
    {
        app.set_tab(Tab::Chat);
        assert_eq!(app.tab(), Tab::Sfx, "Chat blocked");
        assert_eq!(app.status_message(), Some("Close SFX to return to music"));
    }
    let buffer = draw(&mut app, 100, 30);
    let tabs = row_text(&buffer, 1);
    for label in ["Files", "Configs", "Song", "Library", "Export", "SFX"] {
        assert!(tabs.contains(label), "tab {label} remains visible: {tabs}");
    }
    // Clicking a greyed music tab shows the message without switching.
    let song_x = tabs.find(" Song ").expect("Song tab") as u16 + 1;
    click(&mut app, song_x, 1);
    assert_eq!(app.tab(), Tab::Sfx, "greyed tab click blocked");
    assert_eq!(app.status_message(), Some("Close SFX to return to music"));
    // Files stays enabled and reachable.
    let files_x = tabs.find(" Files ").expect("Files tab") as u16 + 1;
    click(&mut app, files_x, 1);
    assert_eq!(app.tab(), Tab::Files, "Files is enabled in SFX mode");
    assert!(app.sfx.is_some(), "Files switch keeps the SFX");
    app.set_tab(Tab::Sfx);
    assert_eq!(app.tab(), Tab::Sfx);

    // Grid-focus brackets cycle the enabled tabs SFX <-> Files.
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, crate::ui::sfx::SfxFocus::Grid);
    press(&mut app, KeyCode::Char('['));
    assert_eq!(app.tab(), Tab::Files);
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.tab(), Tab::Sfx);

    // Music shortcuts/transport are inert; Ctrl+Z does not touch the dropped song.
    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Char('l'));
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.tab(), Tab::Sfx);
    assert!(app.song.is_none());
    assert!(app.sfx_ui.loop_enabled == false);
}

#[test]
fn sfx_dirty_guards_cover_new_open_close_and_quit() {
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Alpha", "t120 c4");
    save_sfx(directory.path(), "Beta", "d4");
    enter_sfx(&mut app);
    type_chars(&mut app, "c4");
    assert!(app.sfx_dirty());

    // New guard: Cancel keeps the draft, Discard replaces it.
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    press(&mut app, KeyCode::Enter); // Cancel
    assert!(app.dialog.is_none());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    assert!(app.sfx_dirty());
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 1);
    assert!(!app.sfx_dirty());

    // Open guard: Cancel returns to the still-dirty picker/editor.
    press(&mut app, KeyCode::Tab); // Neutral -> Text after New
    type_chars(&mut app, "c4");
    press_with(&mut app, KeyCode::Char('o'), KeyModifiers::CONTROL);
    assert!(app.sfx_ui.picker.is_some());
    press(&mut app, KeyCode::Enter); // selects Alpha
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    press(&mut app, KeyCode::Enter); // Cancel
    assert!(app.dialog.is_none());
    assert!(
        app.sfx_ui.picker.is_some(),
        "picker stays open after Cancel"
    );
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    assert!(app.sfx_dirty());
    press(&mut app, KeyCode::Enter); // guard again
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert!(app.sfx_ui.picker.is_none(), "loaded file closes picker");
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Alpha"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("t120 c4"));
    assert!(!app.sfx_dirty());

    // Close guard: Save writes and returns to music; Cancel and Discard work.
    press(&mut app, KeyCode::Tab); // Neutral -> Text after Open
    type_chars(&mut app, " e4");
    press_with(&mut app, KeyCode::Char('w'), KeyModifiers::CONTROL);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    press(&mut app, KeyCode::Enter); // Cancel
    assert!(app.sfx.is_some());
    assert_eq!(app.tab(), Tab::Sfx);
    press_with(&mut app, KeyCode::Char('w'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Left); // Save
    press(&mut app, KeyCode::Enter);
    assert!(app.sfx.is_none(), "closed SFX");
    assert_eq!(app.tab(), Tab::Song);
    assert_eq!(
        SfxService::open(directory.path(), "Alpha")
            .unwrap()
            .voice(0),
        Some("t120 c4 e4")
    );

    // Quit guard: Cancel stays in SFX; Discard quits without returning to music.
    enter_sfx(&mut app);
    type_chars(&mut app, "c5");
    press_with(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    press(&mut app, KeyCode::Enter); // Cancel
    assert!(!app.should_quit());
    assert!(app.sfx.is_some());
    press_with(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert!(app.should_quit(), "quitting from SFX exits");
    assert!(app.sfx.is_some(), "does not return to music");
    assert_eq!(app.tab(), Tab::Sfx);
}

#[test]
fn invalid_bound_sfx_refuses_save_through_the_close_guard() {
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Good", "c4");
    enter_sfx(&mut app);
    press_with(&mut app, KeyCode::Char('o'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Good"));
    press(&mut app, KeyCode::Tab); // Neutral -> Text after Open
    type_chars(&mut app, " zzz");
    assert!(app.sfx_dirty());
    let before = std::fs::read(directory.path().join("sfx").join("Good.bgmrat-sfx")).unwrap();

    press_with(&mut app, KeyCode::Char('w'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Left); // Save
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_some(), "failed save keeps the guard open");
    assert!(app.sfx.is_some(), "still in SFX");
    assert!(app.is_dirty());
    assert!(
        app.status_message().unwrap().contains("MML:"),
        "Pyxel error shown: {:?}",
        app.status_message()
    );
    assert_eq!(
        std::fs::read(directory.path().join("sfx").join("Good.bgmrat-sfx")).unwrap(),
        before
    );
}

#[test]
fn open_picker_lists_saved_sfx_opens_selected_and_surfaces_bad_files() {
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Alpha", "t120 c4");
    save_sfx(directory.path(), "Beta", "d4");
    std::fs::create_dir_all(directory.path().join("sfx")).unwrap();
    std::fs::write(
        directory.path().join("sfx").join("Broken.bgmrat-sfx"),
        b"{not json",
    )
    .unwrap();
    enter_sfx(&mut app);
    app.sfx_ui.loop_enabled = true;
    app.sfx_ui.entry_octave = 8;
    press_with(&mut app, KeyCode::Char('o'), KeyModifiers::CONTROL);
    let buffer = draw(&mut app, 100, 30);
    let frame: String = (0..30).map(|y| row_text(&buffer, y)).collect();
    assert!(frame.contains("Open SFX"), "{frame}");
    assert!(frame.contains("Alpha") && frame.contains("Beta"), "{frame}");
    assert!(frame.contains("Broken"), "{frame}");

    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter); // Beta
    assert!(app.sfx_ui.picker.is_none());
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Beta"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("d4"));
    assert!(!app.sfx_ui.loop_enabled, "open resets loop placeholder");
    assert_eq!(app.sfx_ui.entry_octave, 4, "open resets entry octave");

    // Selecting an invalid saved file leaves the current document untouched.
    press_with(&mut app, KeyCode::Char('o'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down); // Broken
    press(&mut app, KeyCode::Enter);
    assert!(
        app.sfx_ui.picker.is_some(),
        "picker stays for a failed load"
    );
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Beta"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("d4"));
    assert!(
        app.status_message()
            .is_some_and(|message| !message.is_empty()),
        "load error surfaced"
    );
    press(&mut app, KeyCode::Esc);
    assert!(app.sfx_ui.picker.is_none());
}

#[test]
fn closing_sfx_returns_to_startup_style_music_and_files_stay_openable() {
    let (directory, mut app, _log) = super::app();
    seed_song(directory.path(), "Existing");
    crate::ui::files::refresh(&mut app);
    enter_sfx(&mut app);
    assert_eq!(app.sfx_ui.entry_octave, 4);
    app.sfx_ui.loop_enabled = true;
    app.chat
        .push_entry(crate::ui::chat::state::LineKind::Error, "sfx chat");
    press_with(&mut app, KeyCode::Char('w'), KeyModifiers::CONTROL);
    assert!(app.sfx.is_none());
    assert_eq!(app.tab(), Tab::Song);
    let song = app.song().expect("fresh unsaved song");
    assert!(song.patterns.is_empty());
    assert!(song.arrangement.is_empty());
    assert_eq!(app.filename(), None);
    assert!(!app.is_dirty());
    assert!(app.undo.is_empty() && app.redo.is_empty());
    assert!(app.chat.entries.is_empty(), "fresh chat state");
    assert_eq!(app.chat.bound_filename, None);
    assert!(!app.sfx_ui.loop_enabled, "closing resets placeholders");
    assert_eq!(app.sfx_ui.entry_octave, 4);
    assert_eq!(
        app.files
            .iter()
            .map(|row| row.name.as_str())
            .collect::<Vec<_>>(),
        ["Existing"],
        "Files list refreshed and intact"
    );

    app.set_tab(Tab::Files);
    app.file_selection = 0;
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Song);
    assert_eq!(app.filename(), Some("Existing"));
    assert!(!app.is_dirty());
}
