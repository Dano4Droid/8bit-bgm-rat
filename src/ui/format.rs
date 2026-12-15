//! Small shared page helpers: relative modified times, a clickable button
//! row, and enumerated-value cycling.

use std::time::SystemTime;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use crate::model::layout::Layout;

/// The layout's active optional lanes, as `<lane>+<lane>` or `none`.
pub fn layout_text(layout: Layout) -> String {
    let mut parts = Vec::new();
    if layout.sub {
        parts.push("sub");
    }
    if layout.drums {
        parts.push("drums");
    }
    if layout.reverb {
        parts.push("reverb");
    }
    if parts.is_empty() {
        "none".to_owned()
    } else {
        parts.join("+")
    }
}

/// A compact age for a file's modification time.
pub fn format_modified(modified: Option<SystemTime>) -> String {
    let Some(modified) = modified else {
        return "-".to_owned();
    };
    let Ok(age) = SystemTime::now().duration_since(modified) else {
        return "now".to_owned();
    };
    let seconds = age.as_secs();
    match seconds {
        0..=59 => "just now".to_owned(),
        60..=3599 => format!("{}m ago", seconds / 60),
        3600..=86_399 => format!("{}h ago", seconds / 3600),
        _ => format!("{}d ago", seconds / 86_400),
    }
}

/// Render a row of `[Label]` buttons and return each one's rectangle.
pub fn draw_buttons(frame: &mut Frame, area: Rect, labels: &[&str]) -> Vec<Rect> {
    if area.height == 0 {
        return Vec::new();
    }
    let mut text = String::new();
    let mut rects = Vec::with_capacity(labels.len());
    let mut x = area.x;
    for label in labels {
        let cell = format!("[{label}] ");
        let width = label.chars().count() as u16 + 2;
        if x + width > area.x + area.width {
            break;
        }
        rects.push(Rect::new(x, area.y, width, 1));
        text.push_str(&cell);
        x += cell.chars().count() as u16;
    }
    frame.render_widget(
        Paragraph::new(Line::from(text)).style(Style::default().add_modifier(Modifier::DIM)),
        area,
    );
    rects
}

/// Keep `selection` inside the window described by `scroll` and `capacity`.
pub fn ensure_visible(selection: usize, scroll: &mut usize, capacity: usize) {
    if capacity == 0 {
        return;
    }
    if selection < *scroll {
        *scroll = selection;
    } else if selection >= *scroll + capacity {
        *scroll = selection + 1 - capacity;
    }
}

/// Move a selection by `delta`, clamped to `len`.
pub fn move_selection(selection: &mut usize, len: usize, delta: i32) {
    if len == 0 {
        *selection = 0;
        return;
    }
    let last = len - 1;
    *selection = (*selection as i32 + delta).clamp(0, last as i32) as usize;
}

/// Cycle `current` by `delta` within `values`, wrapping at both ends.
///
/// A `current` not in `values` resolves as index 0 before the step, so a
/// forward step lands on the second value and a backward step on the last.
/// An empty `values` returns `current` unchanged.
pub fn cycle_value<T: Copy + PartialEq>(current: T, values: &[T], delta: i32) -> T {
    if values.is_empty() {
        return current;
    }
    let index = values
        .iter()
        .position(|value| *value == current)
        .unwrap_or(0);
    let next = (index as i32 + delta).rem_euclid(values.len() as i32) as usize;
    values[next]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_only_cover_their_labels() {
        let backend = ratatui::backend::TestBackend::new(40, 1);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        let mut rects = Vec::new();
        terminal
            .draw(|frame| rects = draw_buttons(frame, frame.area(), &["New", "Delete"]))
            .unwrap();
        assert_eq!(rects.len(), 2);
        assert_eq!(rects[0], Rect::new(0, 0, 5, 1));
        assert_eq!(rects[1], Rect::new(6, 0, 8, 1));
    }

    #[test]
    fn selection_moves_clamp_and_scroll_follows() {
        let mut selection = 0;
        move_selection(&mut selection, 5, -1);
        assert_eq!(selection, 0);
        move_selection(&mut selection, 5, 10);
        assert_eq!(selection, 4);
        let mut scroll = 0;
        ensure_visible(4, &mut scroll, 2);
        assert_eq!(scroll, 3);
        ensure_visible(0, &mut scroll, 2);
        assert_eq!(scroll, 0);
    }
}
