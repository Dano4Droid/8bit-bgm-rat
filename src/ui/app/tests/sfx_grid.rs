//! SFX grid conversion, note editing, voice selection and stale locking at the
//! App shell seam.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{paste, press, press_with, select_file_row};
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
    app.set_tab(Tab::Files);
    select_file_row(&mut app, FileKind::Sfx, "Saved");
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
fn eventless_hold_is_noop_and_command_typing_waits_for_enter() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "V50 @2");
    ctrl(&mut app, 'g');
    assert_eq!(app.sfx.as_ref().unwrap().grid_voice_timed(0), Some(false));
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("V50 @2"));
    assert_eq!(app.sfx.as_ref().unwrap().grid_timed_rows(), 0);

    // Command cells open the overlay on Enter; direct typing does not edit.
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Tab); // Neutral -> Text
    paste(&mut app, "c4");
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right);
    assert_eq!(app.sfx_ui.grid_column, 1);
    assert_eq!(app.status_message(), None);
    press(&mut app, KeyCode::Char('c'));
    assert_eq!(app.status_message(), Some("Press Enter to edit command"));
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
    assert_eq!(
        app.sfx_ui.focus,
        crate::ui::sfx::SfxFocus::Neutral,
        "Grid -> Neutral"
    );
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
    press(&mut app, KeyCode::Tab); // Grid -> Neutral
    press(&mut app, KeyCode::Tab); // Neutral -> Text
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
