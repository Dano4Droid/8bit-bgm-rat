//! SFX tab input routing: mode-locked keys, voice management, focus and
//! help precedence.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::super::app::App;
use super::{SfxFocus, editor, picker};

const SHOW_CLOSE_HINT: &str = "Close SFX to return to music";

/// Handle one key while an SFX document is active. Music keys never fall
/// through; global Ctrl+Q, dialog/help handling and SFX content are the only
/// owners.
pub(crate) fn key(app: &mut App, key: KeyEvent) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);

    if ctrl {
        let picker_open = app.sfx_ui.picker.is_some();
        if !picker_open {
            if let KeyCode::Char(character) = key.code {
                match character.to_ascii_lowercase() {
                    'o' => {
                        app.open_sfx_picker();
                        return;
                    }
                    'g' => {
                        app.convert_sfx_to_grid();
                        return;
                    }
                    'b' => {
                        app.open_sfx_tempo_editor();
                        return;
                    }
                    't' => {
                        app.trim_sfx_selected_to_cursor();
                        return;
                    }
                    '1'..='4' => {
                        let index = (character as u8 - b'1') as usize;
                        select_voice(app, index);
                        return;
                    }
                    _ => {}
                }
            }
            app.set_status(SHOW_CLOSE_HINT);
        }
        return;
    }

    if alt {
        // Music octave shortcuts are blocked while SFX is active; the SFX
        // editor keeps its own full-range entry octave instead.
        if app.sfx_ui.picker.is_none() {
            match key.code {
                KeyCode::Left => app.shift_sfx_entry_octave(-1),
                KeyCode::Right => app.shift_sfx_entry_octave(1),
                _ => {}
            }
        }
        return;
    }

    if app.sfx_ui.picker.is_some() {
        picker::key(app, key);
        return;
    }

    match key.code {
        KeyCode::F(2) => {
            app.prompt_rename_active_sfx();
            return;
        }
        KeyCode::F(5) => {
            app.toggle_sfx_playback();
            return;
        }
        KeyCode::F(6) => {
            app.toggle_sfx_loop();
            return;
        }
        KeyCode::F(7) => {
            add_voice(app);
            return;
        }
        KeyCode::F(8) => {
            remove_voice(app);
            return;
        }
        KeyCode::Tab if key.modifiers.contains(KeyModifiers::SHIFT) => {
            move_focus(app, false);
            return;
        }
        KeyCode::Tab => {
            move_focus(app, true);
            return;
        }
        KeyCode::BackTab => {
            move_focus(app, false);
            return;
        }
        _ => {}
    }

    match app.sfx_ui.focus {
        SfxFocus::Neutral => neutral_key(app, key),
        SfxFocus::Text => editor::key(app, key),
        SfxFocus::Grid => super::grid::grid_key(app, key),
    }
}

/// Advance or reverse the Neutral → Text → Grid focus ring, closing any open
/// typing group.
fn move_focus(app: &mut App, forward: bool) {
    app.close_sfx_typing_group();
    app.sfx_ui.focus = if forward {
        app.sfx_ui.focus.next()
    } else {
        app.sfx_ui.focus.previous()
    };
    app.status.clear();
}

/// Neutral focus ignores text and grid input; shell keys (`?`, `[` / `]`)
/// and the non-text SFX commands handled above stay active.
fn neutral_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('?') => app.open_help_overlay(),
        KeyCode::Char('[') if !key.modifiers.contains(KeyModifiers::SHIFT) => {
            app.cycle_tab(false);
        }
        KeyCode::Char(']') if !key.modifiers.contains(KeyModifiers::SHIFT) => {
            app.cycle_tab(true);
        }
        _ => {}
    }
}

pub(super) fn select_voice(app: &mut App, index: usize) {
    let count = app.sfx.as_ref().map_or(0, |sfx| sfx.voice_count());
    if index >= count {
        return;
    }
    app.close_sfx_typing_group();
    app.sfx_ui.selected_voice = index;
    app.sfx_ui.grid_column = index * 2;
    let text = app
        .sfx
        .as_ref()
        .and_then(|sfx| sfx.voice(index))
        .unwrap_or("");
    app.sfx_ui.cursor = text.chars().count();
    app.sfx_ui.scroll = 0;
    app.status.clear();
}

fn add_voice(app: &mut App) {
    let Some(sfx) = app.sfx.as_mut() else {
        return;
    };
    match sfx.add_voice() {
        Ok(index) => {
            app.stop_sfx_playback_for_edit();
            app.sfx_ui.selected_voice = index;
            app.sfx_ui.grid_column = index * 2;
            app.sfx_ui.cursor = 0;
            app.sfx_ui.scroll = 0;
            app.clamp_sfx_grid_view();
            app.status.clear();
        }
        Err(error) => app.set_status(error.message()),
    }
}

fn remove_voice(app: &mut App) {
    let selected = editor::selected_voice(app);
    let Some(sfx) = app.sfx.as_mut() else {
        return;
    };
    match sfx.remove_voice(selected) {
        Ok(_) => {
            app.stop_sfx_playback_for_edit();
            let count = app.sfx.as_ref().map_or(1, |sfx| sfx.voice_count());
            let next = selected.min(count.saturating_sub(1));
            app.sfx_ui.selected_voice = next;
            app.sfx_ui.grid_column = next * 2;
            app.sync_text_cursor();
            app.sfx_ui.scroll = 0;
            app.clamp_sfx_grid_view();
            app.status.clear();
        }
        Err(error) => app.set_status(error.message()),
    }
}
