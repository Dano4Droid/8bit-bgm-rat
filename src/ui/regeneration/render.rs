//! Rendering for the regeneration overlay: a scrolled keyboard form with the
//! cursor row lit, an inline error line and the latest result block.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};

use super::super::app::App;
use super::super::format::ensure_visible;
use super::form::Row;

/// Draw the overlay inside the shell's content area.
pub(crate) fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    let Some(state) = app.regeneration.as_ref() else {
        return;
    };
    let title = state.target.title();
    let library = app
        .song
        .as_ref()
        .map_or(app.builtin.as_ref(), |song| &song.libraries);
    let rows = Row::all();
    let values: Vec<String> = rows
        .iter()
        .map(|row| state.form.value_text(*row, library))
        .collect();
    let error = state.error.clone();
    let result_lines = state
        .result
        .as_ref()
        .map_or_else(Vec::new, |result| result.lines());

    let block = Block::bordered().title(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let usable = usize::from(inner.height);
    if usable == 0 {
        return;
    }

    let mut footer: Vec<Line<'static>> = Vec::new();
    if let Some(error) = error {
        footer.push(Line::styled(
            error,
            Style::default().add_modifier(Modifier::BOLD),
        ));
    }
    footer.extend(result_lines.into_iter().map(Line::from));
    footer.truncate(usable.saturating_sub(1));
    let rows_height = usable.saturating_sub(footer.len()).max(1);

    let mut scroll = state.scroll;
    ensure_visible(state.row, &mut scroll, rows_height);
    let cursor = state.row;
    let mut lines: Vec<Line<'static>> = Vec::with_capacity(usable);
    for (index, row) in rows.iter().enumerate().skip(scroll).take(rows_height) {
        lines.push(line_for(*row, index == cursor, &values, index));
    }
    lines.extend(footer);

    frame.render_widget(Paragraph::new(lines), inner);
    if let Some(state) = app.regeneration.as_mut() {
        state.scroll = scroll;
    }
}

fn line_for(row: Row, selected: bool, values: &[String], index: usize) -> Line<'static> {
    let marker = if selected { ">" } else { " " };
    let label = if row.is_action() {
        row.label().to_owned()
    } else {
        format!(
            "{:<20} {}",
            row.label(),
            values.get(index).cloned().unwrap_or_default()
        )
    };
    let text = format!("{marker} {label}");
    if selected {
        Line::styled(
            text,
            Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD),
        )
    } else {
        Line::from(text)
    }
}
