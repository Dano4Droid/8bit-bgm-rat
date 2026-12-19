//! Bracketed-paste handling for the Library editors: the shared name field
//! and the per-page numeric fields, using each field's existing rules. Grid
//! cells and the chords entry/mask table ignore paste unchanged.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::super::app::App;
use super::{LibraryFocus, LibraryState, Page, chords, edit, instruments, tones};

/// Paste into the focused Library editor; non-editor focus and grid cells ignore it.
pub(crate) fn paste(app: &mut App, text: &str) {
    let mut state = std::mem::take(&mut app.library);
    paste_inner(app, &mut state, text);
    app.library = state;
}

fn paste_inner(app: &mut App, state: &mut LibraryState, text: &str) {
    if app.song.is_none() || state.focus != LibraryFocus::Editor {
        return;
    }
    if state.page.is_name_row(state.row) {
        edit::name_row_paste(app, state, text);
        return;
    }
    for character in text.chars() {
        if !accepted(state, character) {
            continue;
        }
        let key = KeyEvent::new(KeyCode::Char(character), KeyModifiers::NONE);
        let _ = match state.page {
            Page::Chords => chords::key(app, state, key),
            Page::Tones => tones::key(app, state, key),
            Page::Instruments => instruments::key(app, state, key),
            _ => false,
        };
    }
}

/// Which characters each page's numeric editor already accepts.
fn accepted(state: &LibraryState, character: char) -> bool {
    match state.page {
        Page::Chords if state.row == 1 => character.is_ascii_digit(),
        Page::Tones if (2..=6).contains(&state.row) => character.is_ascii_digit(),
        Page::Instruments if state.row == 0 => character.is_ascii_hexdigit(),
        Page::Instruments if state.row == 4 || (5..=7).contains(&state.row) => {
            character.is_ascii_digit()
        }
        _ => false,
    }
}
