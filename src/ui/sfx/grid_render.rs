//! Drawing the continuous SFX tracker grid: one column group per voice with
//! note and read-only command cells, scanned up to timed height plus pad row.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use crate::sfx::{GridCell, display_pitch};

use super::super::app::App;
use super::SfxFocus;
use super::layout::truncate;

const NOTE_WIDTH: usize = 5;
const CMD_WIDTH: usize = 12;

pub(crate) fn draw_grid(app: &mut App, frame: &mut Frame, area: Rect) {
    let playback_row = app.sfx_playback_row();
    let Some(sfx) = app.sfx.as_ref() else {
        return;
    };
    let synced = sfx.grid_synced();
    let title = if synced {
        format!(
            "Grid {}",
            sfx.grid_resolution_label()
                .unwrap_or_else(|| "-".to_owned())
        )
    } else {
        "Grid stale — Ctrl+G convert".to_owned()
    };
    let display_rows = sfx.grid_display_rows();
    let voice_count = sfx.voice_count();
    let timed_rows = sfx.grid_timed_rows();
    let block = Block::bordered().title(title);
    let inner = block.inner(area);
    let command_width = command_width(usize::from(inner.width), voice_count);
    let row_capacity = usize::from(inner.height.saturating_sub(1)).max(1);
    let cursor_row = app.sfx_ui.grid_row.min(display_rows.saturating_sub(1));
    app.sfx_ui.grid_row = cursor_row;
    if cursor_row < app.sfx_ui.grid_scroll {
        app.sfx_ui.grid_scroll = cursor_row;
    } else if cursor_row >= app.sfx_ui.grid_scroll + row_capacity {
        app.sfx_ui.grid_scroll = cursor_row + 1 - row_capacity;
    }
    let max_scroll = display_rows.saturating_sub(row_capacity);
    if app.sfx_ui.grid_scroll > max_scroll {
        app.sfx_ui.grid_scroll = max_scroll;
    }
    let scroll = app.sfx_ui.grid_scroll;
    let grid_focus = app.sfx_ui.focus == SfxFocus::Grid;
    let cursor_column = app.sfx_ui.grid_column;

    let mut lines: Vec<Line> = Vec::new();
    let mut heading = format!("{:>3} ", "row");
    for voice in 0..voice_count {
        heading.push_str(&format!(
            "| {:<NOTE_WIDTH$} {:<width$}",
            format!("v{}N", voice + 1),
            format!("v{}C", voice + 1),
            width = command_width,
        ));
    }
    lines.push(Line::from(Span::styled(
        heading,
        Style::default().add_modifier(Modifier::DIM),
    )));

    for row in scroll..display_rows {
        if lines.len() >= row_capacity + 1 {
            break;
        }
        let mut spans: Vec<Span> = Vec::new();
        let marker = if row == timed_rows { "^" } else { " " };
        spans.push(Span::raw(format!("{row:>3}{marker}")));
        for voice_index in 0..voice_count {
            let voice = sfx.grid().voice(voice_index);
            let cell = voice.and_then(|voice| voice.cells.get(row).copied());
            let note_text = match cell {
                Some(GridCell::Note(pitch)) => display_pitch(pitch),
                Some(GridCell::Rest) => "RST".to_owned(),
                Some(GridCell::Hold) => "---".to_owned(),
                None => String::new(),
            };
            let note_selected = grid_focus && cursor_row == row && cursor_column == voice_index * 2;
            spans.push(Span::raw("| "));
            spans.push(Span::styled(
                format!("{:<NOTE_WIDTH$}", truncate(&note_text, NOTE_WIDTH)),
                cell_style(note_selected, cell.is_some()),
            ));
            spans.push(Span::raw(" "));
            let command_text = voice.map_or("", |voice| {
                if row < voice.commands.len() {
                    voice.commands[row].as_str()
                } else if row == voice.cells.len() {
                    voice.tail.as_str()
                } else {
                    ""
                }
            });
            let command_selected =
                grid_focus && cursor_row == row && cursor_column == voice_index * 2 + 1;
            spans.push(Span::styled(
                format!(
                    "{:<width$}",
                    truncate(command_text, command_width),
                    width = command_width
                ),
                cell_style(command_selected, !command_text.is_empty()),
            ));
        }
        let mut line = Line::from(spans);
        if synced && playback_row == Some(row) {
            line = line.style(Style::default().add_modifier(Modifier::REVERSED));
        }
        lines.push(line);
    }
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// Command column width: 12 cells when there is room, shrinking so four
/// voices still fit an 80-column terminal without horizontal clipping.
fn command_width(inner_width: usize, voice_count: usize) -> usize {
    let fixed = 4 + voice_count * (2 + NOTE_WIDTH + 1);
    let available = inner_width.saturating_sub(fixed);
    available
        .checked_div(voice_count.max(1))
        .unwrap_or(CMD_WIDTH)
        .clamp(4, CMD_WIDTH)
}

fn cell_style(selected: bool, present: bool) -> Style {
    let base = if present {
        Style::default()
    } else {
        Style::default().add_modifier(Modifier::DIM)
    };
    if selected {
        base.add_modifier(Modifier::REVERSED)
    } else {
        base
    }
}
