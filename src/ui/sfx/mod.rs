//! SFX tab modules: state, actions, editing, input routing, picker and draw.

mod actions;
mod command;
mod editor;
mod export;
mod files;
mod grid;
mod grid_render;
mod history;
mod key;
mod layout;
mod picker;
mod playback;
mod render;
mod state;
mod tempo;

use super::app::App;

pub(crate) use command::key as command_key;
pub(crate) use editor::selected_voice;
pub(crate) use key::key;
pub(crate) use render::draw;
pub(crate) use state::{CommandEditor, SfxFocus, SfxPicker, SfxUiState};

/// Route bracketed paste into the focused SFX editable surface (command
/// overlay first, then the MML text pane).
pub(crate) fn paste(app: &mut App, text: &str) {
    if command::paste(app, text) {
        return;
    }
    editor::paste(app, text);
}
