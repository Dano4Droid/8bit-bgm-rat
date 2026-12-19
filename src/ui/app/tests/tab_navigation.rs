//! Ticket 02: enabled-tab gating, greyed feedback and Files SFX/New Song entries.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use ratatui::style::Modifier;

use super::{click_tab_label, click_text, enter_sfx, press, press_with, seed_song};
use crate::ui::dialog::Dialog;
use crate::ui::screen::Tab;
use crate::ui::sfx::SfxFocus;
use crate::ui::test_support::{draw, row_text};

fn tab_row(app: &mut crate::ui::App) -> (ratatui::buffer::Buffer, String) {
    let buffer = draw(app, 120, 30);
    let tabs = row_text(&buffer, 1);
    (buffer, tabs)
}

#[test]
fn music_mode_greys_sfx_and_cycling_skips_it_in_both_directions() {
    let (_directory, mut app, _log) = super::app();
    assert_eq!(app.tab(), Tab::Song);
    let (buffer, tabs) = tab_row(&mut app);
    let sfx_x = tabs.find("SFX").expect("SFX tab") as u16;
    assert!(buffer[(sfx_x, 1)].modifier.contains(Modifier::DIM));
    let song_x = tabs.find(" Song ").expect("Song tab") as u16 + 1;
    assert!(buffer[(song_x, 1)].modifier.contains(Modifier::REVERSED));
    assert!(
        !buffer[(sfx_x, 1)].modifier.contains(Modifier::REVERSED),
        "greyed SFX is not the active highlight"
    );
    let files_x = tabs.find(" Files ").expect("Files tab") as u16 + 1;
    assert!(!buffer[(files_x, 1)].modifier.contains(Modifier::DIM));

    // Forward from Song skips SFX at the Export boundary.
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.tab(), Tab::Library);
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.tab(), Tab::Export);
    #[cfg(windows)]
    {
        press(&mut app, KeyCode::Char(']'));
        assert_eq!(app.tab(), Tab::Chat, "Export -> Chat on Windows");
        // Chat input owns printable keys; transcript focus restores shell
        // bracket cycling, which then wraps past greyed SFX to Files.
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::Char(']'));
        assert_eq!(app.tab(), Tab::Files, "Chat wraps to Files");
    }
    #[cfg(not(windows))]
    {
        press(&mut app, KeyCode::Char(']'));
        assert_eq!(app.tab(), Tab::Files, "Export wraps to Files elsewhere");
    }

    // Backward from Files skips SFX too.
    #[cfg(windows)]
    {
        press(&mut app, KeyCode::Char('['));
        assert_eq!(app.tab(), Tab::Chat);
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::Char('['));
        assert_eq!(app.tab(), Tab::Export);
    }
    #[cfg(not(windows))]
    {
        press(&mut app, KeyCode::Char('['));
        assert_eq!(app.tab(), Tab::Export);
    }
    assert!(app.sfx.is_none(), "cycling never enters SFX");
    assert!(app.song.is_some(), "cycling never drops the song");
}

#[test]
fn clicking_or_switching_to_greyed_sfx_in_music_mode_shows_files_feedback() {
    let (_directory, mut app, _log) = super::app();
    app.new_song();
    app.song.as_mut().unwrap().metadata.title = "Keep".to_owned();
    let before = app.song.clone();

    click_tab_label(&mut app, "SFX");
    assert_eq!(app.tab(), Tab::Song, "no switch");
    assert_eq!(app.status_message(), Some("Open or create an SFX in Files"));
    assert!(app.sfx.is_none());
    assert_eq!(app.song, before, "song untouched");

    click_tab_label(&mut app, "Song");
    app.set_tab(Tab::Sfx);
    assert_eq!(app.tab(), Tab::Song, "set_tab refuses disabled SFX");
    assert_eq!(app.status_message(), Some("Open or create an SFX in Files"));
    assert!(app.sfx.is_none());
    assert_eq!(app.song, before);

    // The remaining tab rectangles still switch normally.
    click_tab_label(&mut app, "Files");
    assert_eq!(app.tab(), Tab::Files);
}

#[test]
fn sfx_active_greys_music_tabs_but_files_stays_reachable() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    press(&mut app, KeyCode::Char('c'));
    press(&mut app, KeyCode::Char('4'));
    assert!(app.sfx_dirty());
    let voice = app.sfx.as_ref().unwrap().voice(0).map(str::to_owned);
    let focus = app.sfx_ui.focus;

    let (buffer, tabs) = tab_row(&mut app);
    for label in ["Configs", "Song", "Library", "Export"] {
        let x = tabs.find(label).expect("tab") as u16;
        assert!(
            buffer[(x, 1)].modifier.contains(Modifier::DIM),
            "{label} is greyed while SFX is active"
        );
    }
    #[cfg(windows)]
    {
        let x = tabs.find("Chat").expect("Chat tab") as u16;
        assert!(buffer[(x, 1)].modifier.contains(Modifier::DIM));
    }
    for label in ["Files", "SFX"] {
        let x = tabs.find(label).expect("tab") as u16;
        assert!(
            !buffer[(x, 1)].modifier.contains(Modifier::DIM),
            "{label} stays enabled"
        );
    }

    for tab in [Tab::Configs, Tab::Song, Tab::Library, Tab::Export] {
        app.set_tab(tab);
        assert_eq!(app.tab(), Tab::Sfx, "{tab:?} blocked");
        assert_eq!(app.status_message(), Some("Close SFX to return to music"));
    }
    if cfg!(windows) {
        app.set_tab(Tab::Chat);
        assert_eq!(app.tab(), Tab::Sfx, "Chat greyed and blocked");
        assert_eq!(app.status_message(), Some("Close SFX to return to music"));
    }
    click_tab_label(&mut app, "Song");
    assert_eq!(app.tab(), Tab::Sfx, "greyed click does not switch");
    assert_eq!(app.status_message(), Some("Close SFX to return to music"));

    // Files is reachable without guarding or closing the dirty SFX.
    app.set_tab(Tab::Files);
    assert_eq!(app.tab(), Tab::Files);
    assert!(app.dialog.is_none(), "no guard on Files switch");
    assert!(app.sfx_dirty());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0).map(str::to_owned), voice);

    // Switching back keeps the SFX document and focus state intact.
    app.set_tab(Tab::Sfx);
    assert_eq!(app.tab(), Tab::Sfx);
    assert!(app.dialog.is_none());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0).map(str::to_owned), voice);
    assert_eq!(app.sfx_ui.focus, focus);

    // Brackets cycle the enabled set only: Files <-> SFX in both directions.
    app.set_tab(Tab::Files);
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.tab(), Tab::Sfx);
    assert!(app.sfx.is_some());
    app.set_tab(Tab::Files);
    press(&mut app, KeyCode::Char('['));
    assert_eq!(app.tab(), Tab::Sfx);
    assert!(app.sfx.is_some());

    // Grid-focus brackets toggle SFX <-> Files too.
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Grid);
    press(&mut app, KeyCode::Char('['));
    assert_eq!(app.tab(), Tab::Files);
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.tab(), Tab::Sfx);
    assert!(app.sfx_dirty(), "tab switching never guarded or reset SFX");
}

#[test]
fn files_new_sfx_enters_via_key_and_button_with_guards() {
    // Clean song: N opens a new untitled SFX on the SFX tab in Neutral focus.
    let (_directory, mut app, _log) = super::app();
    app.set_tab(Tab::Files);
    press(&mut app, KeyCode::Char('N'));
    assert!(app.sfx.is_some());
    assert_eq!(app.tab(), Tab::Sfx);
    assert!(app.song.is_none());
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);

    // New SFX button does the same from music mode.
    let (directory, mut app, _log) = super::app();
    seed_song(directory.path(), "Existing");
    crate::ui::files::refresh(&mut app);
    app.set_tab(Tab::Files);
    click_text(&mut app, "New SFX");
    assert!(app.sfx.is_some());
    assert_eq!(app.tab(), Tab::Sfx);
    assert!(app.song.is_none());

    // New Song key in music mode guards the dirty song and lands on Song.
    let (directory, mut app, _log) = super::app();
    seed_song(directory.path(), "Keep");
    crate::ui::files::refresh(&mut app);
    app.open_song_name("Keep");
    app.set_tab(Tab::Files);
    app.mark_edited();
    let before = app.song.clone();
    press(&mut app, KeyCode::Char('n'));
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    assert_eq!(app.tab(), Tab::Files);
    press(&mut app, KeyCode::Enter); // Cancel
    assert!(app.dialog.is_none());
    assert_eq!(app.tab(), Tab::Files);
    assert_eq!(app.song, before);
    assert!(app.is_dirty());
    press(&mut app, KeyCode::Char('n'));
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Song);
    assert!(app.sfx.is_none());
    assert_eq!(app.filename(), None);
    assert!(!app.is_dirty());
    assert!(app.song.as_ref().unwrap().patterns.is_empty());
}

#[test]
fn ctrl_n_follows_the_active_document_kind_and_destination_tab() {
    // Music mode: Ctrl+N is New Song and activates the Song tab.
    let (_directory, mut app, _log) = super::app();
    app.set_tab(Tab::Files);
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert_eq!(app.tab(), Tab::Song);
    assert!(app.song.is_some());
    assert!(app.sfx.is_none());
    assert!(!app.is_dirty());

    // Music dirty guard: Cancel stays on Files; Discard lands on Song.
    let (directory, mut app, _log) = super::app();
    seed_song(directory.path(), "Dirty");
    crate::ui::files::refresh(&mut app);
    app.open_song_name("Dirty");
    app.set_tab(Tab::Files);
    app.mark_edited();
    let before = app.song.clone();
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    press(&mut app, KeyCode::Enter); // Cancel
    assert_eq!(app.tab(), Tab::Files);
    assert_eq!(app.song, before);
    assert!(app.is_dirty());
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Song);
    assert_eq!(app.filename(), None);
    assert!(!app.is_dirty());

    // SFX active on Files: Ctrl+N is New SFX guarding the dirty SFX.
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    press(&mut app, KeyCode::Char('c'));
    press(&mut app, KeyCode::Char('4'));
    assert!(app.sfx_dirty());
    app.set_tab(Tab::Files);
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert!(matches!(app.dialog, Some(Dialog::Dirty { .. })));
    assert_eq!(app.tab(), Tab::Files);
    press(&mut app, KeyCode::Enter); // Cancel
    assert_eq!(app.tab(), Tab::Files);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    assert!(app.sfx_dirty());
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tab(), Tab::Sfx, "New SFX activates the SFX tab");
    assert!(app.sfx.is_some());
    assert!(app.song.is_none());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));
    assert!(!app.sfx_dirty());
}
