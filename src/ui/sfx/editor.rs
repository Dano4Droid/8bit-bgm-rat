//! Multiline MML text editing for the selected SFX voice.

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::super::app::App;
use super::super::sfx::SfxFocus;

/// The selected voice index clamped to the document's voices.
pub(crate) fn selected_voice(app: &App) -> usize {
    let count = app.sfx.as_ref().map_or(1, |sfx| sfx.voice_count());
    app.sfx_ui.selected_voice.min(count.saturating_sub(1))
}

/// The selected voice's current text.
pub(crate) fn selected_text(app: &App) -> String {
    let index = selected_voice(app);
    app.sfx
        .as_ref()
        .and_then(|sfx| sfx.voice(index))
        .unwrap_or("")
        .to_owned()
}

/// Replace the selected voice's text, updating the cursor and clearing status.
/// `coalesce` marks plain typing/deletion runs; explicit boundaries pass
/// `false` and start their own history step.
fn replace_selected(app: &mut App, text: String, cursor: usize, coalesce: bool) {
    let index = selected_voice(app);
    let result = app
        .sfx
        .as_mut()
        .map(|sfx| sfx.edit_voice_text(index, text, coalesce));
    match result {
        Some(Ok(changed)) => {
            if changed {
                app.stop_sfx_playback_for_edit();
            }
            app.status.clear();
        }
        Some(Err(error)) => app.set_status(error.message()),
        None => app.status.clear(),
    }
    app.sfx_ui.cursor = cursor;
    app.sfx_ui.selected_voice = index;
}

/// Char count of `text`.
fn char_len(text: &str) -> usize {
    text.chars().count()
}

/// Insert `inserted` at the selected voice's cursor.
fn insert_at_cursor(app: &mut App, inserted: &str, coalesce: bool) {
    let text = selected_text(app);
    let mut chars: Vec<char> = text.chars().collect();
    let cursor = app.sfx_ui.cursor.min(chars.len());
    let added: Vec<char> = inserted.chars().collect();
    let count = added.len();
    chars.splice(cursor..cursor, added);
    replace_selected(app, chars.into_iter().collect(), cursor + count, coalesce);
}

/// Insert pasted text (normalizing CR/CRLF to LF), including newlines. Paste
/// is its own history step and closes any open typing group.
pub(crate) fn insert_text(app: &mut App, text: &str) {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    insert_at_cursor(app, &normalized, false);
}

/// Route a bracketed paste into the focused SFX text pane.
pub(crate) fn paste(app: &mut App, text: &str) {
    if app.sfx_ui.picker.is_none() && app.sfx_ui.focus == SfxFocus::Text {
        insert_text(app, text);
    }
}

/// Apply one text-pane key. Printable keys — including `?`, `[` and `]` —
/// insert text; editing keys move or delete; Tab/Enter are handled by the
/// caller or as newline here.
pub(crate) fn key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char(c) if !c.is_control() => insert_at_cursor(app, &c.to_string(), true),
        KeyCode::Enter => insert_at_cursor(app, "\n", false),
        KeyCode::Backspace => {
            let text = selected_text(app);
            let mut chars: Vec<char> = text.chars().collect();
            let cursor = app.sfx_ui.cursor.min(chars.len());
            if cursor > 0 {
                chars.remove(cursor - 1);
                replace_selected(app, chars.into_iter().collect(), cursor - 1, true);
            }
        }
        KeyCode::Delete => {
            let text = selected_text(app);
            let mut chars: Vec<char> = text.chars().collect();
            let cursor = app.sfx_ui.cursor.min(chars.len());
            if cursor < chars.len() {
                chars.remove(cursor);
                replace_selected(app, chars.into_iter().collect(), cursor, true);
            }
        }
        KeyCode::Left => {
            let len = char_len(&selected_text(app));
            app.sfx_ui.cursor = app.sfx_ui.cursor.min(len).saturating_sub(1);
        }
        KeyCode::Right => {
            let len = char_len(&selected_text(app));
            app.sfx_ui.cursor = (app.sfx_ui.cursor + 1).min(len);
        }
        KeyCode::Home => {
            app.sfx_ui.cursor = line_start(&selected_text(app), app.sfx_ui.cursor);
        }
        KeyCode::End => {
            let text = selected_text(app);
            let cursor = app.sfx_ui.cursor.min(char_len(&text));
            app.sfx_ui.cursor = line_end(&text, cursor);
        }
        KeyCode::Up => move_vertical(app, -1),
        KeyCode::Down => move_vertical(app, 1),
        _ => {}
    }
}

fn line_start(text: &str, cursor: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let cursor = cursor.min(chars.len());
    chars[..cursor]
        .iter()
        .rposition(|c| *c == '\n')
        .map_or(0, |index| index + 1)
}

fn line_end(text: &str, cursor: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let cursor = cursor.min(chars.len());
    chars[cursor..]
        .iter()
        .position(|c| *c == '\n')
        .map_or(chars.len(), |offset| cursor + offset)
}

fn move_vertical(app: &mut App, delta: i8) {
    let text = selected_text(app);
    let chars: Vec<char> = text.chars().collect();
    let cursor = app.sfx_ui.cursor.min(chars.len());
    let start = line_start(&text, cursor);
    let column = cursor - start;
    let target = if delta < 0 {
        if start == 0 {
            return;
        }
        let previous_end = start - 1;
        let previous_start = chars[..previous_end]
            .iter()
            .rposition(|c| *c == '\n')
            .map_or(0, |index| index + 1);
        previous_start + column.min(previous_end - previous_start)
    } else {
        let end = line_end(&text, cursor);
        if end == chars.len() {
            return;
        }
        let next_start = end + 1;
        let next_end = chars[next_start..]
            .iter()
            .position(|c| *c == '\n')
            .map_or(chars.len(), |offset| next_start + offset);
        next_start + column.min(next_end - next_start)
    };
    app.sfx_ui.cursor = target;
    app.sfx_ui.focus = SfxFocus::Text;
}
