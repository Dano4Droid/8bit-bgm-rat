//! SFX text editor, voices, validation, shortcuts and focus precedence.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{paste, press, press_with, retype, select_file_row, type_text};
use crate::sfx::SfxService;
use crate::ui::dialog::Dialog;
use crate::ui::files::FileKind;
use crate::ui::screen::Tab;
use crate::ui::sfx::SfxFocus;
use crate::ui::test_support::{draw, row_text};

fn enter_sfx(app: &mut crate::ui::App) {
    super::enter_sfx(app);
}

fn type_chars(app: &mut crate::ui::App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

fn frame(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 100, 30);
    (0..30).map(|y| row_text(&buffer, y)).collect()
}

#[test]
fn text_pane_edits_the_selected_voice_and_shows_validation_state_and_errors() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    let text = frame(&mut app);
    assert!(text.contains("SFX"), "{text}");
    assert!(text.contains("untitled"), "{text}");
    assert!(text.contains("voice 1/1"), "{text}");
    assert!(text.contains("valid"), "{text}");

    type_chars(&mut app, "t120 c4 d4");
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("t120 c4 d4"));
    assert!(app.is_dirty());
    assert_eq!(app.status_message(), None);
    let text = frame(&mut app);
    assert!(text.contains("untitled*"), "dirty marker in header: {text}");
    assert!(text.contains("t120 c4 d4"), "text pane shows voice: {text}");

    // Invalid draft stays in memory and shows Pyxel's position/message.
    let expected = crate::sfx::validate_voice("t120 c4 d4 zzz").unwrap_err();
    type_chars(&mut app, " zzz");
    let text = frame(&mut app);
    assert!(text.contains("invalid"), "{text}");
    assert!(text.contains(&expected), "Pyxel error visible: {text}");
    assert!(app.status_text().contains("invalid"));
}

#[test]
fn validation_state_covers_all_voices_and_refusals_name_the_failing_voice() {
    let (directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    type_chars(&mut app, "c4 zzz");
    press(&mut app, KeyCode::F(7));
    type_chars(&mut app, "d4");
    let text = frame(&mut app);
    assert!(text.contains("voice 2/2"), "{text}");
    assert!(
        text.contains("invalid"),
        "other voice invalid shows: {text}"
    );
    assert!(text.contains("voice 1:"), "{text}");

    press_with(&mut app, KeyCode::Char('s'), KeyModifiers::CONTROL);
    type_text(&mut app, "Multi");
    let error = match app.dialog.as_ref().unwrap() {
        Dialog::Text { error, .. } => error.clone().expect("inline error"),
        _ => unreachable!(),
    };
    assert!(error.contains("voice 1:"), "{error}");
    assert!(error.contains("MML:"), "{error}");
    assert!(
        !directory
            .path()
            .join("sfx")
            .join("Multi.bgmrat-sfx")
            .exists()
    );
    press(&mut app, KeyCode::Esc);

    press_with(&mut app, KeyCode::Char('1'), KeyModifiers::CONTROL);
    let text = frame(&mut app);
    assert!(text.contains("voice 1/2"), "{text}");
    assert!(text.contains("invalid"), "{text}");
    assert!(text.contains("voice 1:"), "{text}");
}

#[test]
fn multiline_editing_and_paste_support_cursor_movement_and_newlines() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "t120 c4\r\nd4 e4\n");
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("t120 c4\nd4 e4\n"));
    assert!(app.is_dirty());
    let text = frame(&mut app);
    assert!(text.contains("t120 c4"), "{text}");
    assert!(text.contains("d4 e4"), "{text}");

    // Cursor starts at the end; move up to line 2's matching column, Home/End.
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Home);
    assert_eq!(app.sfx_ui.cursor, 8);
    type_chars(&mut app, "v80 ");
    assert_eq!(
        app.sfx.as_ref().unwrap().voice(0),
        Some("t120 c4\nv80 d4 e4\n")
    );
    assert_eq!(app.sfx_ui.cursor, 12);
    press(&mut app, KeyCode::End);
    assert_eq!(app.sfx_ui.cursor, 17);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        app.sfx.as_ref().unwrap().voice(0),
        Some("t120 c4\nv80 d4 e\n")
    );
    type_chars(&mut app, "5");
    assert_eq!(
        app.sfx.as_ref().unwrap().voice(0),
        Some("t120 c4\nv80 d4 e5\n")
    );
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Delete);
    assert_eq!(
        app.sfx.as_ref().unwrap().voice(0),
        Some("t120 c4\nv80 d4 e\n")
    );
    press(&mut app, KeyCode::Enter);
    assert_eq!(
        app.sfx.as_ref().unwrap().voice(0),
        Some("t120 c4\nv80 d4 e\n\n")
    );
}

#[test]
fn invalid_drafts_refuse_save_and_save_as_until_fixed() {
    let (directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "c4 zzz");
    press_with(&mut app, KeyCode::Char('s'), KeyModifiers::CONTROL);
    match app.dialog.as_ref().expect("untitled Save As prompt") {
        Dialog::Text { title, .. } => assert_eq!(title, "Save SFX as"),
        other => panic!("expected text dialog, got {other:?}"),
    }
    type_text(&mut app, "Broken");
    assert!(
        matches!(app.dialog, Some(Dialog::Text { .. })),
        "dialog stays open"
    );
    let error = match app.dialog.as_ref().unwrap() {
        Dialog::Text { error, .. } => error.clone().expect("inline error"),
        _ => unreachable!(),
    };
    assert!(error.contains("MML:"), "Pyxel error inline: {error}");
    assert!(
        !directory
            .path()
            .join("sfx")
            .join("Broken.bgmrat-sfx")
            .exists(),
        "invalid draft never written"
    );
    press(&mut app, KeyCode::Esc);
    assert!(app.dialog.is_none());
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 zzz"));
    assert!(app.is_dirty());
}

#[test]
fn ctrl_s_saves_bound_sfx_and_ctrl_shift_s_saves_as_with_overwrite_confirm() {
    let (directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    type_chars(&mut app, "c4");
    press_with(&mut app, KeyCode::Char('s'), KeyModifiers::CONTROL);
    assert!(matches!(app.dialog, Some(Dialog::Text { .. })));
    type_text(&mut app, "Sting");
    assert!(app.dialog.is_none());
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Sting"));
    assert!(!app.sfx_dirty());
    assert_eq!(app.status_message(), Some("Saved"));
    let path = directory.path().join("sfx").join("Sting.bgmrat-sfx");
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved["format"], "8bit-bgm-rat-sfx");
    assert_eq!(saved["version"], 1);
    assert_eq!(saved["voices"], serde_json::json!(["c4"]));
    let text = frame(&mut app);
    assert!(text.contains("Sting.bgmrat-sfx"), "{text}");

    // Ctrl+S on a bound SFX saves in place.
    type_chars(&mut app, " d4");
    press_with(&mut app, KeyCode::Char('s'), KeyModifiers::CONTROL);
    assert!(app.dialog.is_none());
    assert!(!app.sfx_dirty());
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved["voices"], serde_json::json!(["c4 d4"]));

    // Ctrl+Shift+S prompts with the bound name and binds the new name.
    press_with(
        &mut app,
        KeyCode::Char('S'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    match app.dialog.as_ref().expect("Save As prompt") {
        Dialog::Text { title, field, .. } => {
            assert_eq!(title, "Save SFX as");
            assert_eq!(field.value(), "Sting");
        }
        other => panic!("expected text dialog, got {other:?}"),
    }
    retype(&mut app, "Other");
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Other"));
    assert!(
        directory
            .path()
            .join("sfx")
            .join("Other.bgmrat-sfx")
            .exists()
    );

    // Existing target asks to overwrite; Cancel leaves binding/content unchanged.
    let mut other = SfxService::new(directory.path());
    other.set_voice_text(0, "e4".into()).unwrap();
    other.save_as("Target", true).unwrap();
    type_chars(&mut app, " e4");
    press_with(
        &mut app,
        KeyCode::Char('S'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    retype(&mut app, "Target");
    assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Other"));
    press(&mut app, KeyCode::Enter); // Cancel is the default/last
    assert!(app.dialog.is_none());
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Other"));
    assert!(app.sfx_dirty(), "cancel keeps the edit dirty");

    press_with(
        &mut app,
        KeyCode::Char('S'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    retype(&mut app, "Target");
    press(&mut app, KeyCode::Left); // Overwrite
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Target"));
    assert!(!app.sfx_dirty());
    assert_eq!(
        SfxService::open(directory.path(), "Target")
            .unwrap()
            .voice(0),
        Some("c4 d4 e4")
    );
}

#[test]
fn voices_select_add_remove_and_respect_bounds() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    type_chars(&mut app, "c4");
    press(&mut app, KeyCode::F(7));
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 2);
    assert_eq!(app.sfx_ui.selected_voice, 1, "F7 selects the new voice");
    assert_eq!(app.sfx.as_ref().unwrap().voice(1), Some(""));
    type_chars(&mut app, "d4");
    let text = frame(&mut app);
    assert!(text.contains("voice 2/2"), "{text}");
    assert!(text.contains("d4"), "{text}");
    assert!(
        !text.contains("c4"),
        "only the selected voice text shows: {text}"
    );

    press_with(&mut app, KeyCode::Char('1'), KeyModifiers::CONTROL);
    assert_eq!(app.sfx_ui.selected_voice, 0);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    assert!(frame(&mut app).contains("c4"));
    press_with(&mut app, KeyCode::Char('4'), KeyModifiers::CONTROL);
    assert_eq!(app.sfx_ui.selected_voice, 0, "missing voice ignored");

    // F8 removes the selected voice and selects the nearest remaining.
    press_with(&mut app, KeyCode::Char('2'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::F(8));
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 1);
    assert_eq!(app.sfx_ui.selected_voice, 0);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    press(&mut app, KeyCode::F(8));
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 1, "one minimum");
    assert!(app.status_message().is_some());

    // Four maximum: the fifth add is refused.
    press(&mut app, KeyCode::F(7));
    press(&mut app, KeyCode::F(7));
    press(&mut app, KeyCode::F(7));
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 4);
    press(&mut app, KeyCode::F(7));
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 4);
    assert!(app.status_message().is_some());

    // Remove a middle voice of three: nearest remaining index is chosen.
    for _ in 0..5 {
        press(&mut app, KeyCode::F(8));
    }
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 1);
    press(&mut app, KeyCode::F(7));
    press(&mut app, KeyCode::F(7));
    press_with(&mut app, KeyCode::Char('2'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::F(8));
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 2);
    assert_eq!(app.sfx_ui.selected_voice, 1);
}

#[test]
fn focus_tab_help_precedence_and_text_bracket_typing() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);
    press(&mut app, KeyCode::Char('?'));
    assert!(!app.help_open, "? types in the text pane");
    press(&mut app, KeyCode::Char('['));
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("?[]"));
    assert_eq!(app.tab(), crate::ui::screen::Tab::Sfx);

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Grid);
    press(&mut app, KeyCode::Char('?'));
    assert!(app.help_open, "? opens help from grid focus");
    assert_eq!(app.current_screen(), crate::ui::screen::Screen::Help);
    press(&mut app, KeyCode::Esc);
    assert!(!app.help_open);

    press(&mut app, KeyCode::Char('['));
    assert_eq!(app.tab(), crate::ui::screen::Tab::Files);
    press(&mut app, KeyCode::Char(']'));
    assert_eq!(app.tab(), crate::ui::screen::Tab::Sfx);
    assert_eq!(
        app.sfx_ui.focus,
        SfxFocus::Grid,
        "focus survives tab switch"
    );
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(
        app.status_message(),
        Some("Convert to grid first (Ctrl+G)"),
        "grid note keys are blocked until the stale text is converted"
    );
    press_with(&mut app, KeyCode::Char('l'), KeyModifiers::CONTROL);
    assert_eq!(
        app.status_message(),
        Some("Close SFX to return to music"),
        "blocked music shortcut shows the mode-lock message"
    );
    // Ctrl+Z/Ctrl+Y now act on the SFX snapshot history from grid focus.
    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(app.status_message(), Some("Undone"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some(""));
    press_with(&mut app, KeyCode::Char('y'), KeyModifiers::CONTROL);
    assert_eq!(app.status_message(), Some("Redone"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("?[]"));

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    press(&mut app, KeyCode::Char('?'));
    assert!(app.help_open, "? opens help in Neutral focus");
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Text);
    press(&mut app, KeyCode::Char('?'));
    assert!(!app.help_open, "? types again in text focus");
}

#[test]
fn new_and_open_reset_loop_and_entry_octave_placeholders() {
    let (directory, mut app, _log) = super::app();
    let mut saved = SfxService::new(directory.path());
    saved.set_voice_text(0, "t120 c4".into()).unwrap();
    saved.save_as("Saved", true).unwrap();
    enter_sfx(&mut app);
    app.sfx_ui.loop_enabled = true;
    app.sfx_ui.entry_octave = 8;
    app.sfx_ui.focus = SfxFocus::Grid;
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert!(!app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 4);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
    assert_eq!(app.sfx_ui.selected_voice, 0);

    app.sfx_ui.loop_enabled = true;
    app.sfx_ui.entry_octave = -1;
    app.set_tab(Tab::Files);
    select_file_row(&mut app, FileKind::Sfx, "Saved");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Saved"));
    assert!(!app.sfx_ui.loop_enabled);
    assert_eq!(app.sfx_ui.entry_octave, 4);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);
}
