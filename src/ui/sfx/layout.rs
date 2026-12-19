//! Shared narrow-terminal fitting for SFX renderers, pickers and overlays.

use ratatui::layout::Rect;

/// Truncate `text` to `width` characters, marking the cut with an ellipsis.
pub(super) fn truncate(text: &str, width: usize) -> String {
    let count = text.chars().count();
    if count <= width {
        return text.to_owned();
    }
    if width == 0 {
        return String::new();
    }
    let mut shortened: String = text.chars().take(width - 1).collect();
    shortened.push('…');
    shortened
}

/// Center a popup of the preferred size inside `area`, clamped so it never
/// exceeds the area and never shrinks below `min_height` unless the area is
/// itself smaller.
pub(super) fn fit_popup(area: Rect, width: u16, height: u16, min_height: u16) -> Rect {
    let width = width.min(area.width.max(1));
    let height = height.max(min_height).min(area.height.max(1));
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    Rect::new(x, y, width, height)
}
