//! Rendering for the generator overlay: a scrolled form list with the cursor row lit.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};

use super::super::app::App;
use super::{GeneratorTarget, Row, RowKind};

/// Draw the overlay inside the shell's content area.
pub(crate) fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    let Some(state) = app.generator.as_ref() else {
        return;
    };
    let rows = state.rows();
    let values = state.values();
    let title = title(app);
    let block = Block::bordered().title(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let usable = usize::from(inner.height);
    if usable == 0 {
        return;
    }
    let mut scroll = state.scroll;
    if state.row < scroll {
        scroll = state.row;
    } else if state.row >= scroll + usable {
        scroll = state.row + 1 - usable;
    }
    let cursor = state.row;
    let error = state.error.clone();
    let mut lines: Vec<Line> = Vec::with_capacity(usable);
    for (index, row) in rows.iter().enumerate().skip(scroll).take(usable) {
        lines.push(line_for(*row, index == cursor, &values, &rows));
    }
    if let Some(error) = error {
        if lines.len() >= usable {
            lines.pop();
        }
        lines.push(Line::styled(
            error,
            Style::default().add_modifier(Modifier::BOLD),
        ));
    }
    frame.render_widget(Paragraph::new(lines), inner);
    if let Some(state) = app.generator.as_mut() {
        state.scroll = scroll;
    }
}

fn line_for(row: Row, selected: bool, values: &[String], rows: &[Row]) -> Line<'static> {
    let marker = if selected { ">" } else { " " };
    let label = match row.kind() {
        RowKind::Action => row.label().to_owned(),
        _ => {
            let index = rows
                .iter()
                .position(|candidate| *candidate == row)
                .unwrap_or(0);
            format!(
                "{:<20} {}",
                row.label(),
                values.get(index).cloned().unwrap_or_default()
            )
        }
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

fn title(app: &App) -> String {
    let target = match app.generator.as_ref().map(|state| state.target) {
        Some(GeneratorTarget::Pattern) => "Generate pattern",
        _ => "Generate song",
    };
    let song = app.song.as_ref();
    let patterns = song.map_or(0, |song| song.patterns.len());
    let slots = song.map_or(0, |song| song.arrangement.len());
    let distinct = song.map_or(0, |song| {
        let mut ids: Vec<crate::model::ids::PatternId> = Vec::new();
        for id in &song.arrangement {
            if !ids.contains(id) {
                ids.push(*id);
            }
        }
        ids.len()
    });
    let seed = app.generator.as_ref().map_or(0, |state| state.form.seed);
    let bars = app.generator.as_ref().map_or(0, |state| state.form.bars);
    format!(
        "Generator — {target}   {patterns} patterns   {} shared slots   {bars} bars   seed {seed}",
        slots.saturating_sub(distinct)
    )
}
