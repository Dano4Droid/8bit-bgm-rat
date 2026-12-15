//! Library sub-tab switching: Shift+[ / Shift+] from any focus.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, press, press_with};
use crate::ui::library::{self, LibraryFocus, Page};
use crate::ui::screen::Tab;

fn dirty_cursor(app: &mut crate::ui::App) {
    app.library.item = 2;
    app.library.list_scroll = 1;
    app.library.row = 1;
    app.library.column = 2;
    app.library.entry = 1;
    app.library.action = 1;
    app.library.error = Some("stale".to_owned());
    app.library.numstock = 3;
    app.library.snapshot_taken = true;
}

fn assert_cursor_reset(app: &crate::ui::App) {
    assert_eq!(app.library.item, 0);
    assert_eq!(app.library.list_scroll, 0);
    assert_eq!(app.library.row, 0);
    assert_eq!(app.library.column, 0);
    assert_eq!(app.library.entry, 0);
    assert_eq!(app.library.action, 0);
    assert_eq!(app.library.error, None);
    assert_eq!(app.library.numstock, 0);
    assert!(!app.library.snapshot_taken);
}

#[test]
fn shift_brace_brackets_switch_sub_tab_from_any_focus_with_wrap_and_cursor_reset() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.set_tab(Tab::Library);
    for focus in [
        LibraryFocus::Subtabs,
        LibraryFocus::List,
        LibraryFocus::Editor,
        LibraryFocus::Actions,
    ] {
        library::show_page(&mut app, Page::Bass);
        app.library.focus = focus;
        dirty_cursor(&mut app);
        press(&mut app, KeyCode::Char('}'));
        assert_eq!(app.library.page, Page::Drums, "next from {focus:?}");
        assert_eq!(app.library.focus, focus, "focus is preserved");
        assert_eq!(app.tab(), Tab::Library, "main tab is unchanged");
        assert_cursor_reset(&app);

        dirty_cursor(&mut app);
        press(&mut app, KeyCode::Char('{'));
        assert_eq!(app.library.page, Page::Bass, "previous from {focus:?}");
        assert_eq!(app.library.focus, focus);
        assert_eq!(app.tab(), Tab::Library);
        assert_cursor_reset(&app);
    }

    // Both directions wrap around the ends of Page::ALL.
    app.library.focus = LibraryFocus::Editor;
    library::show_page(&mut app, Page::Presets);
    app.library.focus = LibraryFocus::Editor;
    press(&mut app, KeyCode::Char('{'));
    assert_eq!(app.library.page, Page::Instruments, "previous wraps");
    assert_eq!(app.library.focus, LibraryFocus::Editor);
    press(&mut app, KeyCode::Char('}'));
    assert_eq!(app.library.page, Page::Presets, "next wraps");
    assert_eq!(app.library.focus, LibraryFocus::Editor);
}

#[test]
fn shift_bracket_plus_shift_and_brace_plus_shift_switch_without_touching_main_tab() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.set_tab(Tab::Library);
    library::show_page(&mut app, Page::Bass);
    app.library.focus = LibraryFocus::List;

    press_with(&mut app, KeyCode::Char('['), KeyModifiers::SHIFT);
    assert_eq!(app.library.page, Page::Chords);
    assert_eq!(app.tab(), Tab::Library, "Shift+[ is not a main-tab switch");
    press_with(&mut app, KeyCode::Char(']'), KeyModifiers::SHIFT);
    assert_eq!(app.library.page, Page::Bass);
    assert_eq!(app.tab(), Tab::Library, "Shift+] is not a main-tab switch");

    // The brace encoding also switches when SHIFT is reported.
    press_with(&mut app, KeyCode::Char('{'), KeyModifiers::SHIFT);
    assert_eq!(app.library.page, Page::Chords);
    press_with(&mut app, KeyCode::Char('}'), KeyModifiers::SHIFT);
    assert_eq!(app.library.page, Page::Bass);

    // Ctrl combos are not sub-tab switches.
    press_with(
        &mut app,
        KeyCode::Char(']'),
        KeyModifiers::SHIFT | KeyModifiers::CONTROL,
    );
    assert_eq!(app.library.page, Page::Bass, "Ctrl+Shift+] does not switch");
    assert_eq!(app.tab(), Tab::Library);
    press_with(&mut app, KeyCode::Char('{'), KeyModifiers::CONTROL);
    assert_eq!(app.library.page, Page::Bass, "Ctrl+{{ does not switch");

    // Bare brackets still switch main tabs from the Library tab.
    press(&mut app, KeyCode::Char('['));
    assert_eq!(app.tab(), Tab::Song);
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.tab(), Tab::Library);
    assert_eq!(app.library.page, Page::Bass);
}

#[test]
fn shift_brackets_switch_sub_tabs_in_read_only_mode_from_any_focus() {
    let (_directory, mut app, _log) = app();
    assert!(app.song.is_none(), "no song is open");
    app.set_tab(Tab::Library);
    for focus in [
        LibraryFocus::Subtabs,
        LibraryFocus::List,
        LibraryFocus::Editor,
        LibraryFocus::Actions,
    ] {
        library::show_page(&mut app, Page::Bass);
        app.library.focus = focus;
        dirty_cursor(&mut app);
        press_with(&mut app, KeyCode::Char(']'), KeyModifiers::SHIFT);
        assert_eq!(app.library.page, Page::Drums, "next from {focus:?}");
        assert_eq!(app.library.focus, focus);
        assert_eq!(app.tab(), Tab::Library);
        assert_cursor_reset(&app);
        press(&mut app, KeyCode::Char('{'));
        assert_eq!(app.library.page, Page::Bass, "previous from {focus:?}");
        assert_eq!(app.library.focus, focus);
    }
    // Wrap-around also holds without a song.
    library::show_page(&mut app, Page::Presets);
    app.library.focus = LibraryFocus::List;
    press(&mut app, KeyCode::Char('{'));
    assert_eq!(app.library.page, Page::Instruments);
    press_with(&mut app, KeyCode::Char('}'), KeyModifiers::SHIFT);
    assert_eq!(app.library.page, Page::Presets);
}

#[test]
fn subtab_bar_arrows_and_hl_no_longer_switch_pages_but_keep_their_focus_jobs() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.set_tab(Tab::Library);
    library::show_page(&mut app, Page::Bass);
    app.library.focus = LibraryFocus::Subtabs;

    for key in [
        KeyCode::Left,
        KeyCode::Right,
        KeyCode::Char('h'),
        KeyCode::Char('l'),
        KeyCode::Char('H'),
        KeyCode::Char('L'),
    ] {
        press(&mut app, key);
        assert_eq!(app.library.page, Page::Bass, "{key:?} must not switch");
        assert_eq!(
            app.library.focus,
            LibraryFocus::Subtabs,
            "{key:?} must not move focus"
        );
    }

    // The sub-tab bar's remaining keys still move focus.
    press(&mut app, KeyCode::Down);
    assert_eq!(app.library.focus, LibraryFocus::List);
    // List arrows keep their focus jobs.
    press(&mut app, KeyCode::Left);
    assert_eq!(app.library.focus, LibraryFocus::Subtabs);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Right);
    assert_eq!(app.library.focus, LibraryFocus::Editor);
    assert_eq!(app.library.page, Page::Bass);

    // Action-bar arrows still select buttons.
    app.library.focus = LibraryFocus::Actions;
    app.library.action = 1;
    press(&mut app, KeyCode::Left);
    assert_eq!(app.library.action, 0);
    press(&mut app, KeyCode::Right);
    assert_eq!(app.library.action, 1);
    assert_eq!(app.library.page, Page::Bass);
}

#[test]
fn shift_brackets_are_blocked_by_help_and_dialogs() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.set_tab(Tab::Library);
    library::show_page(&mut app, Page::Bass);
    app.library.focus = LibraryFocus::List;

    press(&mut app, KeyCode::Char('?'));
    assert!(app.help_open);
    press(&mut app, KeyCode::Char('}'));
    assert_eq!(app.library.page, Page::Bass, "help owns Shift+]");
    press_with(&mut app, KeyCode::Char(']'), KeyModifiers::SHIFT);
    assert_eq!(app.library.page, Page::Bass);
    assert_eq!(app.tab(), Tab::Library);
    press(&mut app, KeyCode::Esc);
    assert!(!app.help_open);

    app.mark_edited();
    press_with(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    assert!(app.dialog.is_some(), "dirty prompt opened");
    press(&mut app, KeyCode::Char('}'));
    assert_eq!(app.library.page, Page::Bass, "dialog owns Shift+]");
    press_with(&mut app, KeyCode::Char('['), KeyModifiers::SHIFT);
    assert_eq!(app.library.page, Page::Bass, "dialog owns Shift+[");
    assert_eq!(app.tab(), Tab::Library);
    assert!(app.dialog.is_some());
    press(&mut app, KeyCode::Esc);
    assert!(app.dialog.is_none(), "Esc cancels the prompt");

    // Once the dialog is gone, the same keys switch again.
    press(&mut app, KeyCode::Char('}'));
    assert_eq!(app.library.page, Page::Drums);
}
