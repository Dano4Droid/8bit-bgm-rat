//! Drawing the SFX tab: header, multiline MML pane, tracker grid, validation
//! and the Open picker overlay.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};

use super::super::app::App;
use super::super::mouse::MouseAction;
use super::{SfxFocus, command, editor, grid_render};

/// Draw the SFX page (and its picker overlay) into `area`.
pub(crate) fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    let Some(sfx) = app.sfx.as_ref() else {
        frame.render_widget(
            Paragraph::new("enter the SFX tab to edit an SFX")
                .block(Block::bordered().title("SFX")),
            area,
        );
        return;
    };
    let selected = editor::selected_voice(app);
    let count = sfx.voice_count();
    let name = match sfx.filename() {
        Some(name) => format!("{name}.bgmrat-sfx"),
        None => "untitled".to_owned(),
    };
    let dirty = if sfx.is_dirty() { "*" } else { "" };
    let voice_text = sfx.voice(selected).unwrap_or("").to_owned();
    let overall = sfx.validate();
    let selected_error = sfx.validate_voice_at(selected).err();
    let state = if overall.is_ok() { "valid" } else { "invalid" };
    let focus = match app.sfx_ui.focus {
        SfxFocus::Text => "text",
        SfxFocus::Grid => "grid",
    };
    let resolution = sfx
        .grid_resolution_label()
        .unwrap_or_else(|| "-".to_owned());
    let tempo = sfx.tempo_label();
    let header = format!(
        "SFX  {name}{dirty}  voice {}/{count}  {state}  focus {focus}  tempo {tempo}  res {resolution}  oct {}  loop {}",
        selected + 1,
        app.sfx_ui.entry_octave,
        if app.sfx_ui.loop_enabled { "on" } else { "off" }
    );
    let mut header_lines = vec![Line::from(Span::styled(
        header,
        Style::default().add_modifier(Modifier::BOLD),
    ))];
    let error_line = match selected_error {
        Some(message) => Some(format!("Error: voice {}: {message}", selected + 1)),
        None => overall
            .err()
            .map(|error| format!("Error: {}", error.message())),
    };
    if let Some(error) = error_line {
        header_lines.push(Line::from(Span::styled(
            error,
            Style::default().fg(Color::Red),
        )));
    }
    let header_height = header_lines.len() as u16;
    let chunks =
        Layout::vertical([Constraint::Length(header_height), Constraint::Min(0)]).split(area);
    app.mouse.push(
        Rect::new(area.x, area.y, area.width, 1.min(area.height)),
        MouseAction::SfxTempo,
    );
    frame.render_widget(Paragraph::new(header_lines), chunks[0]);

    let split =
        Layout::vertical([Constraint::Percentage(35), Constraint::Percentage(65)]).split(chunks[1]);
    let pane = split[0];
    let grid_pane = split[1];

    let title = format!(
        "Voice {} — MML ({})",
        selected + 1,
        match app.sfx_ui.focus {
            SfxFocus::Text => "editing",
            SfxFocus::Grid => "grid focus",
        }
    );
    let block = Block::bordered().title(title);
    let inner = block.inner(pane);
    let (cursor_line, cursor_column) = line_and_column(&voice_text, app.sfx_ui.cursor);
    let lines: Vec<String> = voice_text.split('\n').map(str::to_owned).collect();
    let capacity = usize::from(inner.height.max(1));
    if cursor_line < app.sfx_ui.scroll {
        app.sfx_ui.scroll = cursor_line;
    } else if cursor_line >= app.sfx_ui.scroll + capacity {
        app.sfx_ui.scroll = cursor_line + 1 - capacity;
    }
    let show_cursor = app.sfx_ui.focus == SfxFocus::Text;
    let visible: Vec<Line> = lines
        .iter()
        .enumerate()
        .skip(app.sfx_ui.scroll)
        .take(capacity)
        .map(|(index, line)| {
            if show_cursor && index == cursor_line {
                cursor_line_view(line, cursor_column)
            } else {
                Line::from(line.clone())
            }
        })
        .collect();
    frame.render_widget(
        Paragraph::new(visible)
            .wrap(Wrap { trim: false })
            .block(block),
        pane,
    );

    grid_render::draw_grid(app, frame, grid_pane);

    if app.sfx_ui.picker.is_some() {
        draw_picker(app, frame, area);
    }
    if app.sfx_ui.command_editor.is_some() {
        command::draw_overlay(app, frame, area);
    }
}

fn line_and_column(text: &str, cursor: usize) -> (usize, usize) {
    let mut line = 0;
    let mut column = 0;
    for (index, character) in text.chars().enumerate() {
        if index >= cursor {
            break;
        }
        if character == '\n' {
            line += 1;
            column = 0;
        } else {
            column += 1;
        }
    }
    (line, column)
}

fn cursor_line_view(line: &str, column: usize) -> Line<'static> {
    let chars: Vec<char> = line.chars().collect();
    let column = column.min(chars.len());
    let before: String = chars[..column].iter().collect();
    let after: String = if column < chars.len() {
        chars[column + 1..].iter().collect()
    } else {
        String::new()
    };
    let cursor = chars
        .get(column)
        .map_or_else(|| " ".to_owned(), |character| character.to_string());
    let mut spans = Vec::new();
    if !before.is_empty() {
        spans.push(Span::raw(before));
    }
    spans.push(Span::styled(
        cursor,
        Style::default().add_modifier(Modifier::REVERSED),
    ));
    if !after.is_empty() {
        spans.push(Span::raw(after));
    }
    Line::from(spans)
}

fn draw_picker(app: &mut App, frame: &mut Frame, area: Rect) {
    let Some(picker) = app.sfx_ui.picker.as_ref() else {
        return;
    };
    let width = area.width.saturating_sub(4).clamp(24, 60);
    let wanted = (picker.entries.len() as u16).saturating_add(4);
    let height = wanted.min(area.height).max(5);
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    let popup = Rect::new(x, y, width, height);
    frame.render_widget(Clear, popup);
    let mut lines = Vec::new();
    if picker.entries.is_empty() {
        lines.push(Line::from("(no saved SFX)"));
    } else {
        for (index, entry) in picker.entries.iter().enumerate() {
            let selected = index == picker.selection;
            let marker = if selected { "> " } else { "  " };
            let style = if selected {
                Style::default().add_modifier(Modifier::REVERSED)
            } else {
                Style::default()
            };
            lines.push(Line::from(Span::styled(
                format!("{marker}{}", entry.name),
                style,
            )));
        }
    }
    let visible_rows = usize::from(height.saturating_sub(3));
    if picker.selection >= visible_rows && visible_rows > 0 {
        let start = picker.selection + 1 - visible_rows;
        lines = lines.into_iter().skip(start).take(visible_rows).collect();
    } else {
        lines.truncate(visible_rows);
    }
    lines.push(Line::from(Span::styled(
        "Enter open  F2 rename  Del delete  R refresh  Esc cancel",
        Style::default().add_modifier(Modifier::DIM),
    )));
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().title("Open SFX")),
        popup,
    );
}
