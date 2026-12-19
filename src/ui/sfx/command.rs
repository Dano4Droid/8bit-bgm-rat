//! Command-cell overlay editor: open on Enter from a grid command cell,
//! render the full snippet with wrapping/scrolling and validation errors,
//! commit on Enter, cancel on Esc, and accept bracketed paste.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};

use super::super::app::App;
use super::CommandEditor;

/// Open the overlay for the command cell under the grid cursor.
pub(crate) fn open(app: &mut App) {
    let slice = app.sfx_ui.grid_column / 2;
    let row = app.sfx_ui.grid_row;
    let Some(sfx) = app.sfx.as_ref() else {
        return;
    };
    let Some(grid_voice) = sfx.grid().voice(slice) else {
        return;
    };
    let len = grid_voice.cells.len();
    let (is_tail, initial) = if row < len {
        (
            false,
            grid_voice.commands.get(row).cloned().unwrap_or_default(),
        )
    } else if row == len {
        (true, grid_voice.tail.clone())
    } else {
        return;
    };
    app.close_sfx_typing_group();
    app.sfx_ui.selected_voice = slice;
    app.sfx_ui.command_editor = Some(CommandEditor::new(slice, row, is_tail, &initial));
    app.status.clear();
}

/// Route one key to the open command overlay.
pub(crate) fn key(app: &mut App, key: KeyEvent) {
    let Some(mut editor_state) = app.sfx_ui.command_editor.take() else {
        return;
    };
    match key.code {
        KeyCode::Enter => {
            if key.modifiers.contains(KeyModifiers::CONTROL)
                || key.modifiers.contains(KeyModifiers::ALT)
            {
                app.sfx_ui.command_editor = Some(editor_state);
                return;
            }
            commit(app, editor_state);
            return;
        }
        KeyCode::Esc => {
            app.status.clear();
            return;
        }
        KeyCode::Char(character)
            if !character.is_control()
                && !key.modifiers.contains(KeyModifiers::CONTROL)
                && !key.modifiers.contains(KeyModifiers::ALT) =>
        {
            editor_state.insert(&character.to_string());
            editor_state.error = None;
        }
        KeyCode::Backspace => {
            if editor_state.cursor > 0 {
                let index = editor_state.cursor.min(editor_state.text.len());
                if index > 0 {
                    editor_state.text.remove(index - 1);
                    editor_state.cursor = index - 1;
                }
            }
            editor_state.error = None;
        }
        KeyCode::Delete => {
            if editor_state.cursor < editor_state.text.len() {
                editor_state.text.remove(editor_state.cursor);
            }
            editor_state.error = None;
        }
        KeyCode::Left => {
            editor_state.cursor = editor_state.cursor.min(editor_state.text.len());
            editor_state.cursor = editor_state.cursor.saturating_sub(1);
        }
        KeyCode::Right => {
            editor_state.cursor = (editor_state.cursor + 1).min(editor_state.text.len());
        }
        KeyCode::Home => editor_state.cursor = 0,
        KeyCode::End => editor_state.cursor = editor_state.text.len(),
        _ => {}
    }
    app.sfx_ui.command_editor = Some(editor_state);
}

fn commit(app: &mut App, mut editor_state: CommandEditor) {
    let text = editor_state.value();
    let result = match app.sfx.as_mut() {
        Some(sfx) if editor_state.is_tail => sfx.set_grid_tail(editor_state.voice, &text),
        Some(sfx) => sfx.set_grid_command(editor_state.voice, editor_state.row, &text),
        None => {
            app.sfx_ui.command_editor = Some(editor_state);
            return;
        }
    };
    match result {
        Ok(changed) => {
            if changed {
                app.stop_sfx_playback_for_edit();
                app.sync_text_cursor();
                app.clamp_sfx_grid_view();
            }
            app.status.clear();
        }
        Err(error) => {
            let message = error.message();
            editor_state.error = Some(message.clone());
            app.set_status(message);
            app.sfx_ui.command_editor = Some(editor_state);
        }
    }
}

/// Insert bracketed-paste text into the open command overlay, normalizing
/// line breaks to spaces so the editor stays single-line.
pub(crate) fn paste(app: &mut App, text: &str) -> bool {
    let Some(editor_state) = app.sfx_ui.command_editor.as_mut() else {
        return false;
    };
    let normalized = text.replace("\r\n", " ").replace(['\r', '\n'], " ");
    editor_state.insert(&normalized);
    editor_state.error = None;
    true
}

/// Draw the command overlay centered over the content area.
pub(crate) fn draw_overlay(app: &mut App, frame: &mut Frame, area: Rect) {
    let Some(editor_state) = app.sfx_ui.command_editor.as_mut() else {
        return;
    };
    let width = area.width.saturating_sub(6).clamp(24, 80);
    let height = area.height.saturating_sub(2).clamp(7, 18);
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    let popup = Rect::new(x, y, width, height);
    let inner_width = usize::from(width.saturating_sub(2)).max(1);
    let error_rows = usize::from(editor_state.error.is_some());
    let content_rows = usize::from(height.saturating_sub(2))
        .saturating_sub(error_rows + 1)
        .max(1);

    let chars: Vec<char> = editor_state.text.clone();
    let cursor = editor_state.cursor.min(chars.len());
    let line_count = chars.len() / inner_width + 1;
    let cursor_line = cursor / inner_width;
    if cursor_line < editor_state.scroll {
        editor_state.scroll = cursor_line;
    } else if cursor_line >= editor_state.scroll + content_rows {
        editor_state.scroll = cursor_line + 1 - content_rows;
    }
    let max_scroll = line_count.saturating_sub(content_rows);
    editor_state.scroll = editor_state.scroll.min(max_scroll);

    let mut lines: Vec<Line> = Vec::new();
    for line_index in editor_state.scroll..line_count {
        if lines.len() >= content_rows {
            break;
        }
        let start = line_index * inner_width;
        let end = (start + inner_width).min(chars.len());
        let mut spans: Vec<Span> = Vec::new();
        if start < end {
            if cursor > start {
                let before: String = chars[start..cursor.min(end)].iter().collect();
                if !before.is_empty() {
                    spans.push(Span::raw(before));
                }
            }
            if cursor >= start && cursor < end {
                let current = chars[cursor].to_string();
                spans.push(Span::styled(
                    current,
                    Style::default().add_modifier(Modifier::REVERSED),
                ));
                let after: String = chars[cursor + 1..end].iter().collect();
                if !after.is_empty() {
                    spans.push(Span::raw(after));
                }
            } else if cursor < start {
                let whole: String = chars[start..end].iter().collect();
                spans.push(Span::raw(whole));
            }
        } else if cursor == chars.len() && line_index == cursor_line {
            spans.push(Span::styled(
                " ".to_owned(),
                Style::default().add_modifier(Modifier::REVERSED),
            ));
        }
        lines.push(Line::from(spans));
    }
    if let Some(error) = &editor_state.error {
        lines.push(Line::from(Span::styled(
            error.clone(),
            Style::default().fg(Color::Red),
        )));
    }
    lines.push(Line::from(Span::styled(
        "Enter commit  Esc cancel",
        Style::default().add_modifier(Modifier::DIM),
    )));

    let title = if editor_state.is_tail {
        format!("Command voice {} end", editor_state.voice + 1)
    } else {
        format!(
            "Command voice {} row {}",
            editor_state.voice + 1,
            editor_state.row
        )
    };
    frame.render_widget(Clear, popup);
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().title(title)),
        popup,
    );
}
