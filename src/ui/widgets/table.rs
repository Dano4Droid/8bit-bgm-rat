//! A shared fixed-width table: a header line, clipped rows, and one selected row.
//!
//! Rows are plain strings so a page keeps its own formatting; the table only decides
//! where a row lands. Mouse hit-testing uses [`row_at`], which shares the header offset
//! with [`Table::render`].

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

/// One table column: a header and how many cells it occupies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Column {
    pub header: &'static str,
    pub width: u16,
}

impl Column {
    pub const fn new(header: &'static str, width: u16) -> Self {
        Self { header, width }
    }
}

/// A table over borrowed row data.
pub struct Table<'a> {
    pub columns: &'a [Column],
    pub rows: &'a [Vec<String>],
    pub selected: Option<usize>,
    pub scroll: usize,
    pub focused: bool,
}

impl Table<'_> {
    /// Rows that fit under the header in `area`.
    pub fn capacity(area: Rect) -> usize {
        area.height.saturating_sub(1) as usize
    }

    /// Render the header and the visible rows.
    pub fn render(&self, frame: &mut Frame, area: Rect) {
        if area.height == 0 || area.width == 0 {
            return;
        }
        let header = self.header_line();
        let mut lines = Vec::with_capacity(area.height as usize);
        lines.push(header);
        let visible = Self::capacity(area);
        for index in self.scroll..self.scroll.saturating_add(visible) {
            let Some(row) = self.rows.get(index) else {
                break;
            };
            let line = self.row_line(row, index == self.selected.unwrap_or(usize::MAX));
            lines.push(line);
        }
        frame.render_widget(Paragraph::new(lines), area);
    }

    fn header_line(&self) -> Line<'static> {
        let mut spans = Vec::with_capacity(self.columns.len());
        for column in self.columns {
            spans.push(Span::styled(
                Self::cell_text(column.header, column.width),
                Style::default().add_modifier(Modifier::BOLD),
            ));
        }
        Line::from(spans)
    }

    /// One cell's text clipped to its column width, then padded to it.
    fn cell_text(text: &str, width: u16) -> String {
        let width = width as usize;
        let clipped: String = text.chars().take(width).collect();
        format!("{clipped:<width$}")
    }

    fn row_line(&self, cells: &[String], selected: bool) -> Line<'static> {
        let mut text = String::new();
        for (column, cell) in self.columns.iter().zip(cells) {
            text.push_str(&Self::cell_text(cell, column.width));
        }
        let style = if selected && self.focused {
            Style::default().add_modifier(Modifier::REVERSED)
        } else if selected {
            Style::default().add_modifier(Modifier::UNDERLINED)
        } else {
            Style::default()
        };
        Line::from(Span::styled(text, style))
    }
}

/// The row index under `row` inside `area`, accounting for the header and scroll.
pub fn row_at(area: Rect, row: u16, scroll: usize, len: usize) -> Option<usize> {
    if area.height <= 1 || row <= area.y || row >= area.bottom() {
        return None;
    }
    let index = scroll + (row - area.y - 1) as usize;
    (index < len).then_some(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Rect {
        Rect::new(0, 5, 40, 4)
    }

    #[test]
    fn row_at_skips_the_header_and_honours_scroll() {
        assert_eq!(row_at(area(), 5, 0, 10), None, "header row");
        assert_eq!(row_at(area(), 6, 0, 10), Some(0));
        assert_eq!(row_at(area(), 8, 0, 10), Some(2));
        assert_eq!(row_at(area(), 9, 0, 10), None, "outside the area");
        assert_eq!(row_at(area(), 6, 3, 10), Some(3));
        assert_eq!(row_at(area(), 6, 10, 10), None, "past the end");
    }

    #[test]
    fn header_line_truncates_a_long_header_to_its_column_width() {
        let columns = [Column::new("progression", 6), Column::new("spans", 6)];
        let table = Table {
            columns: &columns,
            rows: &[],
            selected: None,
            scroll: 0,
            focused: false,
        };
        let line = table.header_line();
        let text: String = line
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert_eq!(text, "progrespans ");
        assert_eq!(text.chars().count(), 12, "the sum of the column widths");
    }
}
