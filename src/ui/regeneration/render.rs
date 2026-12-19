//! Rendering for the regeneration overlay: a scrolled keyboard form with the
//! cursor row lit, an aligned read-only baseline column, an inline error line
//! and the latest result block.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use super::super::app::App;
use super::super::format::ensure_visible;
use super::super::operations::regeneration::{RegenerationBaseline, regeneration_baseline};
use super::form::{RegenerationTarget, Row, baseline_text};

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
    let baseline = baseline_for_target(app, &state.target);
    let rows = Row::all();
    let values: Vec<String> = rows
        .iter()
        .map(|row| state.form.value_text(*row, library))
        .collect();
    let baselines: Vec<String> = rows
        .iter()
        .map(|row| {
            baseline.as_ref().map_or_else(String::new, |baseline| {
                baseline_text(*row, baseline, library)
            })
        })
        .collect();
    let value_width = values
        .iter()
        .map(|value| value.chars().count())
        .max()
        .unwrap_or(0)
        .max("value".chars().count());
    let header = format!("  {:<20} {:<value_width$} when not overridden", "", "value");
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
    let body_height = usable.saturating_sub(1);
    if body_height == 0 {
        frame.render_widget(Paragraph::new(Line::from(header)), inner);
        return;
    }
    footer.truncate(body_height.saturating_sub(1));
    let rows_height = body_height.saturating_sub(footer.len()).max(1);

    let mut scroll = state.scroll;
    ensure_visible(state.row, &mut scroll, rows_height);
    let cursor = state.row;
    let mut lines: Vec<Line<'static>> = Vec::with_capacity(usable);
    lines.push(Line::from(header));
    for (index, row) in rows.iter().enumerate().skip(scroll).take(rows_height) {
        lines.push(line_for(
            *row,
            index == cursor,
            &values,
            &baselines,
            index,
            value_width,
        ));
    }
    lines.extend(footer);

    frame.render_widget(Paragraph::new(lines), inner);
    if let Some(state) = app.regeneration.as_mut() {
        state.scroll = scroll;
    }
}

/// Resolve the baseline for the overlay's target from the song's current
/// pattern. A missing or stale target yields no baseline (blank column).
fn baseline_for_target(app: &App, target: &RegenerationTarget) -> Option<RegenerationBaseline> {
    let song = app.song.as_ref()?;
    let pattern = match target {
        RegenerationTarget::Pattern { pattern_id, .. } => song.pattern(*pattern_id),
        RegenerationTarget::ArrangementSlot {
            slot, pattern_id, ..
        } => song
            .arrangement
            .get(*slot)
            .filter(|current| *current == pattern_id)
            .and_then(|_| song.pattern(*pattern_id)),
    }?;
    Some(regeneration_baseline(song, pattern))
}

fn line_for(
    row: Row,
    selected: bool,
    values: &[String],
    baselines: &[String],
    index: usize,
    value_width: usize,
) -> Line<'static> {
    let marker = if selected { ">" } else { " " };
    if row.is_action() {
        let text = format!("{marker} {}", row.label());
        return if selected {
            Line::styled(
                text,
                Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD),
            )
        } else {
            Line::from(text)
        };
    }
    let value = values.get(index).map_or("", String::as_str);
    let baseline = baselines.get(index).map_or("", String::as_str);
    let lead = format!("{marker} {:<20} {value:<value_width$} ", row.label());
    let base_style = if selected {
        Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD)
    } else {
        Style::default()
    };
    Line::from(vec![
        Span::styled(lead, base_style),
        Span::styled(baseline.to_owned(), base_style.add_modifier(Modifier::DIM)),
    ])
}
