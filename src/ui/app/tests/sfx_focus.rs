//! Ticket 03: SFX Neutral → Text → Grid focus ring, bracket/help ownership
//! and paste gating at the App seam.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use ratatui::style::Modifier;

use super::{enter_sfx_neutral, paste, press, press_with, select_file_row};
use crate::sfx::SfxService;
use crate::ui::dialog::Dialog;
use crate::ui::files::FileKind;
use crate::ui::screen::Tab;
use crate::ui::sfx::SfxFocus;
use crate::ui::test_support::{draw, row_text};

fn save_sfx(directory: &std::path::Path, name: &str, text: &str) {
    let mut service = SfxService::new(directory);
    service.set_voice_text(0, text.to_owned()).unwrap();
    service.save_as(name, true).unwrap();
}

fn header_contains(app: &mut crate::ui::App, text: &str) -> bool {
    let buffer = draw(app, 100, 30);
    row_text(&buffer, 2).contains(text)
}

fn reversed_cells_on_row_with(app: &mut crate::ui::App, needle: &str) -> usize {
    let buffer = draw(app, 100, 30);
    let y = (0..30)
        .find(|y| row_text(&buffer, *y).contains(needle))
        .unwrap_or_else(|| panic!("{needle} rendered"));
    (0..100)
        .filter(|x| buffer[(*x, y)].modifier.contains(Modifier::REVERSED))
        .count()
}

#[test]
fn focus_ring_cycles_forward_and_back_with_header_and_text_cursor() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx_neutral(&mut app);
    assert!(header_contains(&mut app, "focus neutral"));
    assert!(!header_contains(&mut app, "focus text"));
    let buffer = draw(&mut app, 100, 30);
    let hints = row_text(&buffer, 29);
    assert!(hints.contains("Tab focus neutral"), "{hints}");
    assert!(hints.contains("[] tabs"), "{hints}");
    assert!(hints.contains("? help"), "{hints}");

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);
    assert!(header_contains(&mut app, "focus text"));
    let buffer = draw(&mut app, 100, 30);
    let hints = row_text(&buffer, 29);
    assert!(hints.contains("Tab grid"), "{hints}");
    assert!(hints.contains("? types"), "{hints}");
    paste(&mut app, "c4");
    assert!(
        reversed_cells_on_row_with(&mut app, "c4") > 0,
        "text-pane cursor shows in Text focus"
    );

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Grid);
    assert!(header_contains(&mut app, "focus grid"));
    let buffer = draw(&mut app, 100, 30);
    let hints = row_text(&buffer, 29);
    assert!(hints.contains("Tab neutral"), "{hints}");
    assert!(hints.contains("? help"), "{hints}");

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    assert!(header_contains(&mut app, "focus neutral"));
    assert_eq!(
        reversed_cells_on_row_with(&mut app, "c4"),
        0,
        "text-pane cursor hides outside Text focus"
    );

    // Shift+Tab reverses: Neutral -> Grid -> Text -> Neutral.
    press(&mut app, KeyCode::BackTab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Grid);
    press(&mut app, KeyCode::BackTab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);
    assert!(
        reversed_cells_on_row_with(&mut app, "c4") > 0,
        "cursor returns in Text focus"
    );
    press_with(&mut app, KeyCode::Tab, KeyModifiers::SHIFT);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
}

#[test]
fn entries_start_neutral_and_tab_switching_preserves_focus() {
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Alpha", "c4");
    enter_sfx_neutral(&mut app);

    // Switching SFX <-> Files keeps whichever focus state SFX had.
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);
    app.set_tab(Tab::Files);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);
    app.set_tab(Tab::Sfx);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Grid);
    app.set_tab(Tab::Files);
    app.set_tab(Tab::Sfx);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Grid);

    // New SFX resets from Grid back to Neutral.
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    assert_eq!(app.tab(), Tab::Sfx);

    // Opening a saved SFX from Files resets to Neutral too.
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Grid);
    app.set_tab(Tab::Files);
    select_file_row(&mut app, FileKind::Sfx, "Alpha");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Alpha"));
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    assert_eq!(app.tab(), Tab::Sfx);
}

#[test]
fn neutral_ignores_text_grid_paste_and_cycles_help_and_brackets() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx_neutral(&mut app);

    for key in [
        KeyCode::Char('c'),
        KeyCode::Char('4'),
        KeyCode::Char('x'),
        KeyCode::Enter,
        KeyCode::Backspace,
        KeyCode::Delete,
        KeyCode::Left,
        KeyCode::Right,
        KeyCode::Up,
        KeyCode::Down,
        KeyCode::PageUp,
        KeyCode::PageDown,
        KeyCode::Home,
        KeyCode::End,
    ] {
        press(&mut app, key);
    }
    paste(&mut app, "c4 d4");
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));
    assert!(!app.sfx_dirty());
    assert_eq!(app.sfx_ui.cursor, 0);
    assert_eq!((app.sfx_ui.grid_row, app.sfx_ui.grid_column), (0, 0));
    assert!(!app.help_open);
    assert_eq!(app.tab(), Tab::Sfx);

    // `[` / `]` cycle only the enabled SFX <-> Files pair and keep focus.
    press(&mut app, KeyCode::Char('['));
    assert_eq!(app.tab(), Tab::Files);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.tab(), Tab::Sfx);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);

    // `?` opens help; Esc closes it.
    press(&mut app, KeyCode::Char('?'));
    assert!(app.help_open);
    press(&mut app, KeyCode::Esc);
    assert!(!app.help_open);
}

#[test]
fn neutral_keeps_non_text_commands_and_document_shortcuts() {
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Alpha", "c4");
    enter_sfx_neutral(&mut app);

    press(&mut app, KeyCode::F(7));
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 2);
    press(&mut app, KeyCode::F(8));
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 1);
    press_with(&mut app, KeyCode::Char('1'), KeyModifiers::CONTROL);
    assert_eq!(app.sfx_ui.selected_voice, 0);
    press_with(&mut app, KeyCode::Right, KeyModifiers::ALT);
    assert_eq!(app.sfx_ui.entry_octave, 5);

    press(&mut app, KeyCode::F(2));
    assert_eq!(app.status_message(), Some("save first"));

    press_with(&mut app, KeyCode::Char('b'), KeyModifiers::CONTROL);
    match app.dialog.as_ref().expect("tempo prompt") {
        Dialog::Text { title, .. } => assert_eq!(title, "SFX tempo"),
        other => panic!("expected SFX tempo prompt, got {other:?}"),
    }
    press(&mut app, KeyCode::Esc);

    press_with(&mut app, KeyCode::Char('t'), KeyModifiers::CONTROL);
    assert_eq!(app.status_message(), Some("Nothing to trim"));
    press_with(&mut app, KeyCode::Char('g'), KeyModifiers::CONTROL);
    assert_eq!(app.status_message(), Some("Converted to grid"));
    press(&mut app, KeyCode::F(5));
    assert_eq!(app.status_message(), Some("nothing to play"));

    // Document shortcut: Ctrl+S prompts Save As on the untitled SFX.
    press_with(&mut app, KeyCode::Char('s'), KeyModifiers::CONTROL);
    match app.dialog.as_ref().expect("Save SFX as prompt") {
        Dialog::Text { title, .. } => assert_eq!(title, "Save SFX as"),
        other => panic!("expected Save SFX as prompt, got {other:?}"),
    }
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    assert_eq!(app.tab(), Tab::Sfx);
}

#[test]
fn text_focus_types_question_and_brackets_and_tab_moves_to_grid() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx_neutral(&mut app);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);

    for character in "[c4]0?".chars() {
        press(&mut app, KeyCode::Char(character));
    }
    assert!(!app.help_open, "? types in Text focus");
    assert_eq!(app.tab(), Tab::Sfx, "brackets type in Text focus");
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("[c4]0?"));
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Grid);
}

#[test]
fn grid_focus_keeps_tracker_help_brackets_and_tab_moves_to_neutral() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx_neutral(&mut app);
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Grid);

    // Tracker note keys work in Grid focus.
    press(&mut app, KeyCode::Char('c'));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T120 C16"));

    press(&mut app, KeyCode::Char('?'));
    assert!(app.help_open);
    press(&mut app, KeyCode::Esc);

    press(&mut app, KeyCode::Char('['));
    assert_eq!(app.tab(), Tab::Files);
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.tab(), Tab::Sfx);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Grid);

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    let before = app.sfx.as_ref().unwrap().voice(0).map(str::to_owned);
    press(&mut app, KeyCode::Char('d'));
    paste(&mut app, "e4");
    assert_eq!(
        app.sfx.as_ref().unwrap().voice(0).map(str::to_owned),
        before,
        "Neutral ignores grid keys and paste"
    );
}

#[test]
fn paste_applies_only_in_text_focus_on_the_sfx_tab_or_command_overlay() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx_neutral(&mut app);
    paste(&mut app, "c4");
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""), "Neutral");

    press(&mut app, KeyCode::Tab);
    paste(&mut app, "c4");
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"), "Text");
    press(&mut app, KeyCode::Tab);
    paste(&mut app, " d4");
    assert_eq!(
        app.sfx.as_ref().unwrap().voice(0),
        Some("c4"),
        "Grid ignores paste"
    );

    // Files ignores paste even while the preserved SFX focus is Text.
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);
    app.set_tab(Tab::Files);
    paste(&mut app, " e4");
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    app.set_tab(Tab::Sfx);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);
    paste(&mut app, " e4");
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 e4"));

    // The command-cell overlay keeps its own key and paste capture.
    press_with(&mut app, KeyCode::Char('g'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Tab); // Text -> Grid
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Enter);
    assert!(app.sfx_ui.command_editor.is_some(), "overlay opened");
    press(&mut app, KeyCode::Char('?'));
    paste(&mut app, "V50");
    assert_eq!(app.sfx_ui.command_editor.as_ref().unwrap().value(), "?V50");
    assert!(!app.help_open);
    app.set_tab(Tab::Files);
    paste(&mut app, "X");
    assert_eq!(
        app.sfx_ui.command_editor.as_ref().unwrap().value(),
        "?V50",
        "Files ignores paste into the hidden overlay"
    );
}
