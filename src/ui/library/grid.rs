//! Shared 16-cell grid rendering for the Bass, Drums and Rhythms editors.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::super::app::App;
use super::super::mouse::MouseAction;

/// Cell width in the drawn rows.
const CELL_WIDTH: u16 = 2;

/// Draw one labelled 16-cell row, with an optional cursor and preview playhead.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_row(
    app: &mut App,
    frame: &mut Frame,
    area: Rect,
    y: u16,
    mouse_row: usize,
    label: &str,
    cells: &[String],
    cursor: Option<usize>,
    playhead: Option<usize>,
) {
    if y >= area.bottom() {
        return;
    }
    let prefix = format!("  {label:<6} ");
    let mut spans = vec![Span::raw(prefix.clone())];
    for (index, cell) in cells.iter().enumerate() {
        let focused = cursor == Some(index);
        let playing = playhead == Some(index);
        let style = if focused {
            Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else if playing {
            Style::default().add_modifier(Modifier::UNDERLINED)
        } else {
            Style::default()
        };
        let text = match cell.chars().next() {
            Some('\0') => '·',
            Some(character) => character,
            None => '?',
        };
        spans.push(Span::styled(format!("{text} "), style));
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)),
        Rect::new(area.x, y, area.width, 1),
    );
    let start = area.x + prefix.chars().count() as u16;
    for index in 0..cells.len() {
        let x = start + index as u16 * CELL_WIDTH;
        if x < area.right() {
            app.mouse.push(
                Rect::new(x, y, CELL_WIDTH.min(area.right() - x), 1),
                MouseAction::LibraryCell {
                    row: mouse_row,
                    column: index,
                },
            );
        }
    }
}

/// The display token for a bass degree cell.
pub(super) fn bass_cell(cell: Option<u8>) -> String {
    match cell {
        None => "\0".to_owned(),
        Some(0) => "0".to_owned(),
        Some(degree) => degree.to_string(),
    }
}

/// The display token for a drum cell.
pub(super) fn drum_cell(cell: Option<u8>) -> String {
    match cell {
        None => "\0".to_owned(),
        Some(key) => crate::model::note::DrumKey::new(key)
            .map_or_else(|| "?".to_owned(), |key| key.label().to_string()),
    }
}

/// The display token for a rhythm cell.
pub(super) fn rhythm_cell(cell: crate::model::rhythm::RhythmCell) -> String {
    use crate::model::rhythm::RhythmCell;
    match cell {
        RhythmCell::Hold => "\0".to_owned(),
        RhythmCell::Onset => "0".to_owned(),
        RhythmCell::Rest => "-".to_owned(),
    }
}
