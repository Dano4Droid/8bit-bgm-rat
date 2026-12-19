//! Bracketed paste into the tracker's text-like editors: the tone editor's
//! name and numeric rows and the params popup's numeric rows. The grid cells
//! and cycle-only span editor ignore paste.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::super::app::App;
use super::{params, tone};

/// Route paste to the open tracker editor, if it is a text or numeric field.
pub(crate) fn paste(app: &mut App, text: &str) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    if tracker.tone.editing {
        paste_tone(app, text);
    } else if tracker.params.is_some() {
        paste_params(app, text);
    }
}

fn paste_tone(app: &mut App, text: &str) {
    let row = app.tracker.as_ref().map_or(0, |tracker| tracker.tone.row);
    let accepts: fn(char) -> bool = match row {
        0 => |c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'),
        2..=6 => |c| c.is_ascii_digit(),
        _ => return,
    };
    for character in text.chars().filter(|c| accepts(*c)) {
        tone::key(
            app,
            KeyEvent::new(KeyCode::Char(character), KeyModifiers::NONE),
        );
    }
}

fn paste_params(app: &mut App, text: &str) {
    for character in text.chars().filter(|c| c.is_ascii_digit()) {
        params::key(
            app,
            KeyEvent::new(KeyCode::Char(character), KeyModifiers::NONE),
        );
    }
}
