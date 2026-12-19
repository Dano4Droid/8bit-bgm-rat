//! Seam 3: shell input, tab wrapping, octave clamping and click audition.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use ratatui::style::Modifier;

use super::{app, click, generated, press, press_with, wheel};
use crate::ui::App;
use crate::ui::screen::Tab;
use crate::ui::strip::STRIP_WIDTH;
use crate::ui::test_support::{Call, RecordingAudio, draw};

#[test]
fn startup_opens_a_new_unsaved_song_on_the_song_tab() {
    let (directory, _app, _log) = app();
    super::seed_song(directory.path(), "Saved");

    let (audio, _log) = RecordingAudio::new();
    let app = App::new(Box::new(audio), directory.path());

    assert_eq!(app.tab(), Tab::Song, "startup lands on the Song tab");
    let song = app.song().expect("startup opens a fresh song");
    assert!(song.patterns.is_empty(), "fresh song, not a restored one");
    assert!(
        song.arrangement.is_empty(),
        "fresh song, not a restored one"
    );
    assert_eq!(app.filename(), None, "no file association at startup");
    assert!(!app.is_dirty(), "new-song semantics: not dirty");
}

#[test]
fn brackets_cycle_music_tabs_to_the_sfx_boundary_and_keep_shift_meanings() {
    let (_directory, mut app, _log) = app();
    assert_eq!(app.tab(), Tab::Song);
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.tab(), Tab::Library);
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.tab(), Tab::Export);
    #[cfg(windows)]
    {
        press(&mut app, KeyCode::Char(']'));
        assert_eq!(app.tab(), Tab::Chat, "] skips greyed SFX to Chat");
        assert_eq!(
            app.chat.focus,
            crate::ui::chat::ChatFocus::Neutral,
            "Chat activation enters Neutral, never Input"
        );
        // Neutral keeps shell bracket cycling: the very next bracket leaves
        // Chat, wrapping past greyed SFX to Files, without any Tab.
        press(&mut app, KeyCode::Char(']'));
        assert_eq!(app.tab(), Tab::Files, "] wraps from Chat to Files");
    }
    #[cfg(not(windows))]
    {
        press(&mut app, KeyCode::Char(']'));
        assert_eq!(app.tab(), Tab::Files, "] skips greyed SFX and wraps");
    }
    assert!(app.sfx.is_none(), "cycling never enters SFX");
    assert!(app.song.is_some(), "the song stays open");
    // `]` from Files cycles to Configs, still skipping SFX.
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.tab(), Tab::Configs);
    // Text typed into the SFX tab can only happen after explicit entry;
    // cycling never reaches SFX from music mode.
    press(&mut app, KeyCode::Char('['));
    assert_eq!(app.tab(), Tab::Files);

    let (_directory, mut app2, _log) = super::app();
    assert_eq!(app2.tab(), Tab::Song);
    press(&mut app2, KeyCode::Char('['));
    assert_eq!(app2.tab(), Tab::Configs, "previous wraps");
    press(&mut app2, KeyCode::Char('['));
    assert_eq!(app2.tab(), Tab::Files, "previous wraps to Files");

    // Shift+[ / Shift+] never switch main tabs, in either encoding.
    press(&mut app2, KeyCode::Char(']'));
    assert_eq!(app2.tab(), Tab::Configs);
    press_with(&mut app2, KeyCode::Char(']'), KeyModifiers::SHIFT);
    assert_eq!(app2.tab(), Tab::Configs);
    press_with(&mut app2, KeyCode::Char('['), KeyModifiers::SHIFT);
    assert_eq!(app2.tab(), Tab::Configs);
    press(&mut app2, KeyCode::Char('}'));
    assert_eq!(app2.tab(), Tab::Configs);
    press(&mut app2, KeyCode::Char('{'));
    assert_eq!(app2.tab(), Tab::Configs);
}

#[test]
fn alt_arrows_change_the_octave_and_clamp_at_both_ends() {
    let (directory, mut app, _log) = app();
    assert_eq!(app.input_octave(), 2);
    press_with(&mut app, KeyCode::Right, KeyModifiers::ALT);
    press_with(&mut app, KeyCode::Right, KeyModifiers::ALT);
    assert_eq!(app.input_octave(), 4);
    press_with(&mut app, KeyCode::Right, KeyModifiers::ALT);
    assert_eq!(app.input_octave(), 4, "clamped at the top");

    for _ in 0..6 {
        press_with(&mut app, KeyCode::Left, KeyModifiers::ALT);
    }
    assert_eq!(app.input_octave(), 0, "clamped at the bottom");

    let settings = crate::storage::SettingsStore::new(
        directory.path().join(crate::storage::SETTINGS_FILE_NAME),
    );
    assert_eq!(settings.load().input_octave, 0, "persisted on change");
}

#[test]
fn the_persisted_octave_is_read_back_at_startup() {
    let (directory, mut app, _log) = app();
    press_with(&mut app, KeyCode::Right, KeyModifiers::ALT);
    press_with(&mut app, KeyCode::Right, KeyModifiers::ALT);
    drop(app);
    let (audio, _log) = RecordingAudio::new();
    let app = App::new(Box::new(audio), directory.path());
    assert_eq!(app.input_octave(), 4);
}

#[test]
fn octave_arrows_dim_at_the_ends() {
    let (_directory, mut app, _log) = app();
    let buffer = draw(&mut app, 100, 30);
    let left = buffer[(0, 28)].modifier;
    let right = buffer[(STRIP_WIDTH - 1, 28)].modifier;
    assert!(!left.contains(Modifier::DIM), "left arrow active at o=2");
    assert!(!right.contains(Modifier::DIM), "right arrow active at o=2");

    press_with(&mut app, KeyCode::Left, KeyModifiers::ALT);
    press_with(&mut app, KeyCode::Left, KeyModifiers::ALT);
    let buffer = draw(&mut app, 100, 30);
    assert!(buffer[(0, 28)].modifier.contains(Modifier::DIM));
    assert!(
        !buffer[(STRIP_WIDTH - 1, 28)]
            .modifier
            .contains(Modifier::DIM)
    );

    for _ in 0..4 {
        press_with(&mut app, KeyCode::Right, KeyModifiers::ALT);
    }
    let buffer = draw(&mut app, 100, 30);
    assert!(!buffer[(0, 28)].modifier.contains(Modifier::DIM));
    assert!(
        buffer[(STRIP_WIDTH - 1, 28)]
            .modifier
            .contains(Modifier::DIM)
    );
}

#[test]
fn clicking_a_key_auditions_without_touching_the_song_or_dirty_flag() {
    let (_directory, mut app, log) = app();
    app.new_song();
    log.borrow_mut().clear();
    let before = app.song.clone();
    draw(&mut app, 100, 30);
    // White cell 2 is note 0: C of the lowest octave.
    click(&mut app, 2, 28);
    assert_eq!(log.borrow().as_slice(), &[Call::Note(0, 0)]);
    assert_eq!(app.song, before, "no step written");
    assert!(!app.is_dirty(), "audition never dirties");
    assert!(app.cursor.is_none(), "the tracker cursor stays put");
    assert!(app.step_view.is_none());
}

#[test]
fn audition_uses_the_selected_tone_then_the_selected_instrument() {
    let (_directory, mut app, log) = app();
    log.borrow_mut().clear();
    app.selected_tone = Some(5);
    draw(&mut app, 100, 30);
    click(&mut app, 2, 28);
    assert_eq!(log.borrow().as_slice(), &[Call::Note(0, 5)]);

    log.borrow_mut().clear();
    let instrument = app.builtin.instruments[0].id;
    app.selected_tone = None;
    app.selected_instrument = Some(instrument);
    draw(&mut app, 100, 30);
    click(&mut app, 2, 28);
    assert_eq!(
        log.borrow().as_slice(),
        &[Call::Instrument(0, instrument, 0)]
    );
}

#[test]
fn audition_is_silent_when_the_library_has_no_tones() {
    let (_directory, mut app, log) = app();
    log.borrow_mut().clear();
    app.song.as_mut().unwrap().libraries.tones.clear();
    draw(&mut app, 100, 30);
    click(&mut app, 2, 28);
    assert!(log.borrow().is_empty());
}

#[test]
fn auditions_and_octave_shifts_work_during_playback() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    app.tab = Tab::Song;
    press(&mut app, KeyCode::Char(' '));
    assert!(app.is_playing(), "playback started");
    log.borrow_mut().clear();
    app.selected_tone = Some(0);
    let buffer = draw(&mut app, 100, 30);
    assert!(
        !buffer[(0, 28)].modifier.contains(Modifier::DIM),
        "left arrow not dimmed during playback"
    );
    assert!(
        !buffer[(STRIP_WIDTH - 1, 28)]
            .modifier
            .contains(Modifier::DIM),
        "right arrow not dimmed during playback"
    );
    click(&mut app, 2, 28);
    assert_eq!(
        log.borrow().as_slice(),
        &[Call::Note(0, 0)],
        "audition reaches the seam during playback, transport calls untouched"
    );
    assert!(app.is_playing(), "the click leaves the transport running");
    press_with(&mut app, KeyCode::Right, KeyModifiers::ALT);
    assert_eq!(app.input_octave(), 3, "octave shifts during playback");
}

#[test]
fn octave_shifts_are_refused_inside_a_tracker_range_selection() {
    let (_directory, mut app, _log) = app();
    super::open_tracker(&mut app);
    app.tracker.as_mut().unwrap().range_anchor = Some((1, 0));
    press_with(&mut app, KeyCode::Right, KeyModifiers::ALT);
    assert_eq!(app.input_octave(), 2, "refused inside a range selection");
    app.tracker.as_mut().unwrap().range_anchor = None;
    press_with(&mut app, KeyCode::Right, KeyModifiers::ALT);
    assert_eq!(app.input_octave(), 3, "shifts again once the range is gone");
}

#[test]
fn a_strip_click_while_a_dialog_is_open_does_nothing() {
    let (_directory, mut app, log) = app();
    app.new_song();
    log.borrow_mut().clear();
    app.mark_edited();
    press_with(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    assert!(app.dialog.is_some(), "dirty prompt opened");
    draw(&mut app, 100, 30);
    click(&mut app, 2, 28);
    assert!(log.borrow().is_empty(), "dialog blocks strip clicks");
    assert!(app.dialog.is_some());
    assert!(!app.should_quit());

    press(&mut app, KeyCode::Esc);
    assert!(app.dialog.is_none());
    assert!(!app.should_quit(), "Cancel aborts the quit");
    draw(&mut app, 100, 30);
    click(&mut app, 2, 28);
    assert_eq!(log.borrow().as_slice(), &[Call::Note(0, 0)]);
}

#[test]
fn clicking_the_strip_arrows_changes_the_octave() {
    let (directory, mut app, _log) = app();
    draw(&mut app, 100, 30);
    click(&mut app, STRIP_WIDTH - 1, 28);
    assert_eq!(app.input_octave(), 3);
    click(&mut app, 0, 27);
    assert_eq!(app.input_octave(), 2);
    let settings = crate::storage::SettingsStore::new(
        directory.path().join(crate::storage::SETTINGS_FILE_NAME),
    );
    assert_eq!(settings.load().input_octave, 2);
}

#[test]
fn the_mouse_registry_selects_rows_and_the_wheel_scrolls_the_list() {
    let (directory, mut app, _log) = app();
    for name in ["A", "B", "C", "D", "E", "F"] {
        super::seed_song(directory.path(), name);
    }
    for name in ["G", "H"] {
        super::seed_sfx(directory.path(), name);
    }
    app.set_tab(Tab::Files);
    let buffer = draw(&mut app, 120, 30);
    assert!(buffer.area.height == 30);

    // The table starts under the heading; row 4 is the first song.
    click(&mut app, 4, 5);
    assert_eq!(app.file_selection, 1);

    wheel(&mut app, 10, 5, true);
    assert_eq!(app.file_selection, 4, "wheel selects further down the list");
    wheel(&mut app, 10, 5, true);
    assert_eq!(
        app.file_selection, 7,
        "one selection and wheel continue across songs into SFX"
    );
    assert_eq!(
        app.files[app.file_selection].kind,
        crate::ui::files::FileKind::Sfx
    );
    wheel(&mut app, 10, 5, false);
    assert_eq!(app.file_selection, 4, "wheel up moves back");
    wheel(&mut app, 10, 5, false);
    assert_eq!(app.file_selection, 1);
}

#[test]
fn audition_tone_precedence_prefers_the_tracker_lane_over_the_pool() {
    let (_directory, mut app, log) = app();
    log.borrow_mut().clear();
    app.selected_tone = None;
    app.tracker_lane_tone = Some(7);
    draw(&mut app, 100, 30);
    click(&mut app, 2, 28);
    assert_eq!(log.borrow().as_slice(), &[Call::Note(0, 7)]);
}

#[test]
fn a_tab_rect_includes_its_padding_and_trailing_character() {
    let (_directory, mut app, _log) = app();
    draw(&mut app, 100, 30);
    // " Files " spans 0..7; clicking its final `s` still switches to Files.
    app.tab = Tab::Export;
    draw(&mut app, 100, 30);
    click(&mut app, 5, 1);
    assert_eq!(app.tab(), Tab::Files);
}

#[test]
fn an_open_overlay_swallows_tab_clicks_like_a_dialog() {
    let (_directory, mut app, _log) = app();
    super::open_tracker(&mut app);
    draw(&mut app, 100, 30);
    // " Library " spans 22..31 on the tab row.
    click(&mut app, 25, 1);
    assert_eq!(
        app.tab(),
        Tab::Song,
        "tab click is swallowed under the tracker"
    );
    assert!(app.tracker.is_some(), "the tracker stays open");
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker.is_none());

    press(&mut app, KeyCode::Char('g'));
    assert!(app.generator.is_some(), "G opens the generator overlay");
    draw(&mut app, 100, 30);
    click(&mut app, 25, 1);
    assert_eq!(
        app.tab(),
        Tab::Song,
        "tab click is swallowed under the generator"
    );
    press(&mut app, KeyCode::Esc);
    assert!(app.generator.is_none());

    press(&mut app, KeyCode::Char('?'));
    assert!(app.help_open, "? opens help");
    draw(&mut app, 100, 30);
    click(&mut app, 25, 1);
    assert_eq!(app.tab(), Tab::Song, "tab click is swallowed under help");
    assert!(app.help_open, "help stays open");
}

#[test]
fn a_dialog_blocks_wheel_scrolling_too() {
    let (directory, mut app, _log) = app();
    for name in ["A", "B", "C", "D", "E"] {
        super::seed_song(directory.path(), name);
    }
    crate::ui::files::refresh(&mut app);
    app.mark_edited();
    press_with(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    assert!(app.dialog.is_some());
    draw(&mut app, 120, 30);
    let before = app.file_selection;
    wheel(&mut app, 10, 5, true);
    assert_eq!(app.file_selection, before, "the dialog captures the wheel");
}
