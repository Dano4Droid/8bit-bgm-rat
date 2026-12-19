//! The Open SFX picker overlay key handling.

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::super::app::App;
use super::super::dialog::{Dialog, Intent};
use super::super::format::move_selection;

pub(crate) fn key(app: &mut App, key: KeyEvent) {
    let Some(picker) = app.sfx_ui.picker.as_mut() else {
        return;
    };
    match key.code {
        KeyCode::Up => move_selection(&mut picker.selection, picker.entries.len(), -1),
        KeyCode::Down => move_selection(&mut picker.selection, picker.entries.len(), 1),
        KeyCode::PageUp => move_selection(&mut picker.selection, picker.entries.len(), -10),
        KeyCode::PageDown => move_selection(&mut picker.selection, picker.entries.len(), 10),
        KeyCode::Home => picker.selection = 0,
        KeyCode::End => picker.selection = picker.entries.len().saturating_sub(1),
        KeyCode::Esc => app.sfx_ui.picker = None,
        KeyCode::F(2) => app.prompt_rename_picker_sfx(),
        KeyCode::Delete => app.prompt_delete_picker_sfx(),
        KeyCode::Char('r') | KeyCode::Char('R') => app.refresh_sfx_picker(None),
        KeyCode::Enter => {
            let Some(name) = picker
                .entries
                .get(picker.selection)
                .map(|entry| entry.name.clone())
            else {
                return;
            };
            if app.sfx_dirty() {
                // Keep the picker open behind the guard: Cancel returns to it.
                app.dialog = Some(Dialog::dirty(Intent::OpenSfx(name)));
            } else {
                app.open_sfx_name(&name);
            }
        }
        _ => {}
    }
}
