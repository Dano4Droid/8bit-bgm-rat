//! SFX grid conversion, note editing, voice selection and stale locking at the
//! App shell seam.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{paste, press, press_with, retype};
use crate::sfx::{GridCell, SfxService};
use crate::ui::screen::Tab;
use crate::ui::test_support::{draw, row_text};

fn enter_sfx(app: &mut crate::ui::App) {
    app.set_tab(Tab::Sfx);
    assert!(app.sfx.is_some());
}

fn frame(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 100, 30);
    (0..30).map(|y| row_text(&buffer, y)).collect()
}

fn ctrl(app: &mut crate::ui::App, key: char) {
    press_with(app, KeyCode::Char(key), KeyModifiers::CONTROL);
}

fn alt(app: &mut crate::ui::App, code: KeyCode) {
    press_with(app, code, KeyModifiers::ALT);
}

#[test]
fn header_resolution_is_new_1_16_stale_dash_and_computed_after_convert() {
    let (directory, mut app, _log) = super::app();
    let mut saved = SfxService::new(directory.path());
    saved.set_voice_text(0, "c4 d4".into()).unwrap();
    saved.save_as("Saved", true).unwrap();

    enter_sfx(&mut app);
    let text = frame(&mut app);
    assert!(text.contains("res 1/16"), "{text}");
    assert!(text.contains("oct 4"), "{text}");

    paste(&mut app, "c4 d4");
    let text = frame(&mut app);
    assert!(text.contains("res -"), "text edit marks stale: {text}");
    assert!(!app.sfx.as_ref().unwrap().grid_synced());

    ctrl(&mut app, 'g');
    let text = frame(&mut app);
    assert!(text.contains("res 1/4"), "{text}");
    assert!(text.contains("C4") && text.contains("D4"), "{text}");

    // Opening a saved SFX starts empty/stale at resolution `-`.
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    if app.dialog.is_some() {
        press(&mut app, KeyCode::Left);
        press(&mut app, KeyCode::Enter);
    }
    ctrl(&mut app, 'o');
    press(&mut app, KeyCode::Enter);
    let text = frame(&mut app);
    assert!(text.contains("res -"), "{text}");
    assert!(text.contains("stale"), "stale grid indicator: {text}");
    let sfx = app.sfx.as_ref().unwrap();
    assert!(!sfx.grid_synced());
    assert_eq!(sfx.grid_timed_rows(), 0);
    assert_eq!(sfx.grid_resolution_label(), None);

    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    let text = frame(&mut app);
    assert!(text.contains("res 1/16"), "{text}");
    assert!(app.sfx.as_ref().unwrap().grid_synced());
    assert_eq!(app.sfx.as_ref().unwrap().grid_timed_rows(), 0);
    assert_eq!(app.sfx.as_ref().unwrap().grid_display_rows(), 1);
}

#[test]
fn alt_left_right_adjust_entry_octave_over_full_range_and_reset() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    alt(&mut app, KeyCode::Left);
    assert_eq!(app.sfx_ui.entry_octave, 3);
    assert!(frame(&mut app).contains("oct 3"));
    for _ in 0..10 {
        alt(&mut app, KeyCode::Left);
    }
    assert_eq!(app.sfx_ui.entry_octave, -1);
    for _ in 0..20 {
        alt(&mut app, KeyCode::Right);
    }
    assert_eq!(app.sfx_ui.entry_octave, 9);

    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert_eq!(app.sfx_ui.entry_octave, 4);
    assert!(frame(&mut app).contains("oct 4"));
}

#[test]
fn grid_note_entry_rest_hold_backspace_and_entry_octave() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, crate::ui::sfx::SfxFocus::Grid);

    press(&mut app, KeyCode::Char('c'));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T120 C16"));
    assert_eq!(
        app.sfx.as_ref().unwrap().grid_cell(0, 0),
        Some(GridCell::Note(60))
    );
    assert!(app.sfx_dirty());
    assert!(frame(&mut app).contains("C4"));

    // Typing replaces in place (pattern key `v` is D).
    press(&mut app, KeyCode::Char('v'));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T120 D16"));
    assert_eq!(
        app.sfx.as_ref().unwrap().grid_cell(0, 0),
        Some(GridCell::Note(62))
    );

    // Backspace clears back to Hold; Space holds; r/- write Rest.
    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        app.sfx.as_ref().unwrap().grid_cell(0, 0),
        Some(GridCell::Hold)
    );
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T120 R16"));
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(
        app.sfx.as_ref().unwrap().grid_cell(0, 0),
        Some(GridCell::Hold)
    );
    press(&mut app, KeyCode::Char('r'));
    assert_eq!(
        app.sfx.as_ref().unwrap().grid_cell(0, 0),
        Some(GridCell::Rest)
    );
    press(&mut app, KeyCode::Char('-'));
    assert_eq!(
        app.sfx.as_ref().unwrap().grid_cell(0, 0),
        Some(GridCell::Rest)
    );

    // Pattern keys cover all twelve semitones at the entry octave.
    press(&mut app, KeyCode::Char('.'));
    assert_eq!(
        app.sfx.as_ref().unwrap().grid_cell(0, 0),
        Some(GridCell::Note(71))
    );
    alt(&mut app, KeyCode::Right);
    assert_eq!(app.sfx_ui.entry_octave, 5);
    press(&mut app, KeyCode::Down);
    assert_eq!(app.sfx_ui.grid_row, 1);
    press(&mut app, KeyCode::Char('c'));
    assert_eq!(
        app.sfx.as_ref().unwrap().grid_cell(0, 1),
        Some(GridCell::Note(72))
    );
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T120 B16 O5 C16"));
}

#[test]
fn eventless_hold_is_noop_and_command_cells_are_read_only() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "V50 @2");
    ctrl(&mut app, 'g');
    assert_eq!(app.sfx.as_ref().unwrap().grid_voice_timed(0), Some(false));
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("V50 @2"));
    assert_eq!(app.sfx.as_ref().unwrap().grid_timed_rows(), 0);

    // Command cell is read-only in this ticket.
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    paste(&mut app, "c4");
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right);
    assert_eq!(app.sfx_ui.grid_column, 1);
    assert_eq!(app.status_message(), None);
    press(&mut app, KeyCode::Char('c'));
    assert_eq!(app.status_message(), Some("Command cells are read-only"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
}

#[test]
fn grid_cursor_selection_ctrl_voices_and_voice_add_remove_update_grid() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "c4 d4");
    press(&mut app, KeyCode::F(7));
    paste(&mut app, "e4 f4");
    ctrl(&mut app, '1');
    assert_eq!(app.sfx_ui.selected_voice, 0);
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, crate::ui::sfx::SfxFocus::Grid);
    assert_eq!(app.sfx_ui.grid_column, 0);

    // Moving into another voice's cell selects that voice and its text pane.
    press(&mut app, KeyCode::Right);
    assert_eq!(app.sfx_ui.grid_column, 1);
    assert_eq!(app.sfx_ui.selected_voice, 0);
    press(&mut app, KeyCode::Right);
    assert_eq!(app.sfx_ui.grid_column, 2);
    assert_eq!(app.sfx_ui.selected_voice, 1);
    assert!(frame(&mut app).contains("voice 2/2"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(1), Some("e4 f4"));

    // Ctrl+2 selects voice 2 and places the grid cursor on its note cell.
    ctrl(&mut app, '2');
    assert_eq!(app.sfx_ui.selected_voice, 1);
    assert_eq!(app.sfx_ui.grid_column, 2);
    ctrl(&mut app, '1');
    assert_eq!(app.sfx_ui.selected_voice, 0);
    assert_eq!(app.sfx_ui.grid_column, 0);

    // Vertical cursor clamps to the editable pad row at timed height.
    for _ in 0..5 {
        press(&mut app, KeyCode::Down);
    }
    assert_eq!(app.sfx_ui.grid_row, 2);
    for _ in 0..5 {
        press(&mut app, KeyCode::Up);
    }
    assert_eq!(app.sfx_ui.grid_row, 0);

    // F7 adds an eventless voice column; F8 removes the selected voice.
    press(&mut app, KeyCode::F(7));
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 3);
    assert_eq!(app.sfx_ui.selected_voice, 2);
    assert_eq!(app.sfx_ui.grid_column, 4);
    assert_eq!(app.sfx.as_ref().unwrap().grid_voice_timed(2), Some(false));
    press(&mut app, KeyCode::F(8));
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 2);
    assert_eq!(app.sfx_ui.selected_voice, 1);
    assert_eq!(app.sfx_ui.grid_column, 2);
}

#[test]
fn manual_text_edit_stales_and_locks_grid_until_convert_and_refusal_stays_stale() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "c4 d4");
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Char('r'));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T120 R4 D4"));

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, crate::ui::sfx::SfxFocus::Text);
    press(&mut app, KeyCode::End);
    paste(&mut app, " e4");
    assert!(!app.sfx.as_ref().unwrap().grid_synced());
    assert!(frame(&mut app).contains("res -"));

    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Char('c'));
    assert_eq!(app.status_message(), Some("Convert to grid first (Ctrl+G)"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T120 R4 D4 e4"));

    ctrl(&mut app, 'g');
    assert!(app.sfx.as_ref().unwrap().grid_synced());

    // Invalid MML refuses Convert with per-voice Pyxel reason and stays stale.
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::End);
    paste(&mut app, " zzz");
    ctrl(&mut app, 'g');
    let message = app.status_message().expect("refusal status");
    assert!(
        message.contains("voice 1") && message.contains("MML:"),
        "{message}"
    );
    assert!(!app.sfx.as_ref().unwrap().grid_synced());
    assert!(frame(&mut app).contains("res -"));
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
    ctrl(&mut app, 'o');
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
    press(&mut app, KeyCode::Tab);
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
    assert!(text.contains("15  |"), "cursor row visible: {text}");
}
