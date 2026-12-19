//! SFX grid trim, rendering, scroll and save/open shell tests.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{paste, press, press_with, retype, select_file_row};
use crate::sfx::{GridCell, SfxService};
use crate::ui::files::FileKind;
use crate::ui::screen::Tab;
use crate::ui::test_support::{draw, row_text};

fn enter_sfx(app: &mut crate::ui::App) {
    super::enter_sfx(app);
}

fn frame(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 100, 30);
    (0..30).map(|y| row_text(&buffer, y)).collect()
}

fn ctrl(app: &mut crate::ui::App, key: char) {
    press_with(app, KeyCode::Char(key), KeyModifiers::CONTROL);
}

#[test]
fn ctrl_t_trim_shortens_discards_row_commands_keeps_tail_and_noops_with_status() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "c4 V50 d4 V60 e4 f4 @2");
    ctrl(&mut app, 'g');
    let text = frame(&mut app);
    assert!(
        text.contains("V50") && text.contains("V60") && text.contains("@2"),
        "{text}"
    );
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Down);
    ctrl(&mut app, 't');
    assert_eq!(app.status_message(), Some("Trimmed"));
    assert_eq!(
        app.sfx.as_ref().unwrap().voice(0),
        Some("T120 C4 V50 D4 @2")
    );
    assert_eq!(app.sfx.as_ref().unwrap().grid_tail(0), Some("@2"));
    assert_eq!(app.sfx.as_ref().unwrap().grid_command(0, 1), Some("V50"));
    assert_eq!(app.sfx.as_ref().unwrap().grid_timed_rows(), 2);

    ctrl(&mut app, 't');
    assert_eq!(app.status_message(), Some("Nothing to trim"));
    assert_eq!(
        app.sfx.as_ref().unwrap().voice(0),
        Some("T120 C4 V50 D4 @2")
    );

    // Eventless trim is a no-op with status.
    press(&mut app, KeyCode::F(7));
    assert_eq!(app.sfx.as_ref().unwrap().grid_voice_timed(1), Some(false));
    ctrl(&mut app, 't');
    assert_eq!(app.status_message(), Some("Nothing to trim"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(1), Some(""));
}

#[test]
fn grid_renders_columns_commands_tail_and_undo_restores_text_and_grid_atomically() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "c4 d4");
    press(&mut app, KeyCode::F(7));
    paste(&mut app, "V50 @2 e4");
    press(&mut app, KeyCode::F(7));
    paste(&mut app, "V60 @2");
    ctrl(&mut app, 'g');
    let sfx = app.sfx.as_ref().unwrap();
    assert_eq!(sfx.grid_timed_rows(), 2);
    assert_eq!(sfx.grid_voice_timed(2), Some(false));
    assert_eq!(sfx.grid_tail(2), Some("V60 @2"));
    let text = frame(&mut app);
    for needle in ["C4", "D4", "E4", "V50 @2", "V60 @2", "v1N", "v2N", "v3N"] {
        assert!(text.contains(needle), "grid shows {needle:?}: {text}");
    }

    ctrl(&mut app, '1');
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Char('r'));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T120 R4 D4"));
    assert_eq!(
        app.sfx.as_ref().unwrap().grid_cell(0, 0),
        Some(GridCell::Rest)
    );
    assert!(frame(&mut app).contains("RST"));

    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 d4"));
    assert_eq!(
        app.sfx.as_ref().unwrap().grid_cell(0, 0),
        Some(GridCell::Note(60))
    );
    assert!(app.sfx.as_ref().unwrap().grid_synced());
    assert!(frame(&mut app).contains("C4"));

    press_with(&mut app, KeyCode::Char('y'), KeyModifiers::CONTROL);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T120 R4 D4"));
    assert_eq!(
        app.sfx.as_ref().unwrap().grid_cell(0, 0),
        Some(GridCell::Rest)
    );
}

#[test]
fn save_and_open_stale_resolution_dash_and_new_resets_history() {
    let (directory, mut app, _log) = super::app();
    let mut saved = SfxService::new(directory.path());
    saved.set_voice_text(0, "c4 d4".into()).unwrap();
    saved.save_as("Saved", true).unwrap();

    enter_sfx(&mut app);
    app.set_tab(Tab::Files);
    select_file_row(&mut app, FileKind::Sfx, "Saved");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Saved"));
    assert!(frame(&mut app).contains("res -"));
    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 d4"));

    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert!(app.sfx.as_ref().unwrap().grid_synced());
    assert!(frame(&mut app).contains("res 1/16"));
}

#[test]
fn save_still_requires_valid_mml_after_grid_edits() {
    let (directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Char('c'));
    press_with(&mut app, KeyCode::Char('s'), KeyModifiers::CONTROL);
    retype(&mut app, "Sting");
    assert!(!app.sfx_dirty());
    let path = directory.path().join("sfx").join("Sting.bgmrat-sfx");
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(value["voices"], serde_json::json!(["T120 C16"]));

    // Manual invalid text marks stale and Save refuses with Pyxel's error.
    press(&mut app, KeyCode::Tab); // Grid -> Neutral
    press(&mut app, KeyCode::Tab); // Neutral -> Text
    press(&mut app, KeyCode::End);
    paste(&mut app, " zzz");
    press_with(&mut app, KeyCode::Char('s'), KeyModifiers::CONTROL);
    assert!(app.status_message().unwrap().contains("MML:"));
    assert!(app.sfx_dirty());
}

#[test]
fn grid_scrolls_to_keep_a_long_voice_cursor_visible() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(
        &mut app,
        "c4 c4 c4 c4 c4 c4 c4 c4 c4 c4 c4 c4 c4 c4 c4 c4 c4 c4 c4 c4",
    );
    ctrl(&mut app, 'g');
    assert_eq!(app.sfx.as_ref().unwrap().grid_timed_rows(), 20);
    press(&mut app, KeyCode::Tab);
    for _ in 0..15 {
        press(&mut app, KeyCode::Down);
    }
    assert_eq!(app.sfx_ui.grid_row, 15);
    let _ = frame(&mut app);
    assert!(app.sfx_ui.grid_scroll > 0, "grid scrolls to cursor row");
    let text = frame(&mut app);
    assert!(text.contains(" 15 |"), "cursor row visible: {text}");
}
