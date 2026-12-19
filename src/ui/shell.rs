//! The shell frame: status line, tab row, content, the three strip rows and the hints.
//!
//! [`ShellLayout::new`] is the pure layout ladder seam: at 30+ rows every row exists;
//! below 30 the hints go; below 29 the drum abbreviations go while the bar row stays;
//! below 28 the bar row goes too and only the two key rows remain above the hints.

use ratatui::Frame;
use ratatui::layout::Rect;

use super::App;
use super::screen::Tab;
use super::sfx::SfxFocus;

/// Rows of chrome above the content: status plus tabs.
pub const HEADER_ROWS: u16 = 2;

/// The shell's row rectangles for one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellLayout {
    pub area: Rect,
    pub status: Rect,
    pub tabs: Rect,
    pub content: Rect,
    pub bar_row: Option<Rect>,
    pub sharp_row: Option<Rect>,
    pub white_row: Option<Rect>,
    pub hints: Option<Rect>,
}

impl ShellLayout {
    /// Split `area` according to the supported degradation ladder.
    pub fn new(area: Rect) -> Self {
        let height = area.height;
        let status = Rect::new(area.x, area.y, area.width, 1.min(height));
        let tabs = Rect::new(
            area.x,
            area.y.saturating_add(1),
            area.width,
            u16::from(height > 1),
        );
        let bottom = area.y + height;

        // Allocate from the bottom up: hints first (when they fit), then the three strip
        // rows, with content taking whatever is left above the bar row.
        let mut cursor = bottom;
        let hints = (height >= 30).then(|| {
            cursor = cursor.saturating_sub(1);
            Rect::new(area.x, cursor, area.width, 1)
        });
        cursor = cursor.saturating_sub(1);
        let white_row = Rect::new(area.x, cursor, area.width, 1);
        cursor = cursor.saturating_sub(1);
        let sharp_row = Rect::new(area.x, cursor, area.width, 1);
        let bar_row = (height >= 28).then(|| {
            cursor = cursor.saturating_sub(1);
            Rect::new(area.x, cursor, area.width, 1)
        });

        let content_top = area.y.saturating_add(HEADER_ROWS).min(bottom);
        let content_bottom = bar_row.map_or(sharp_row.y, |row| row.y).min(bottom);
        let content = Rect::new(
            area.x,
            content_top,
            area.width,
            content_bottom.saturating_sub(content_top),
        );

        Self {
            area,
            status,
            tabs,
            content,
            bar_row,
            sharp_row: (height >= 2).then_some(sharp_row),
            white_row: (height >= 1).then_some(white_row),
            hints,
        }
    }

    /// Whether the bar row has room for the drum abbreviations (29+ rows).
    pub fn shows_drum_abbreviations(&self) -> bool {
        self.area.height >= 29
    }
}

/// The rectangles of each tab label, shared by rendering and the mouse registry.
pub fn tab_rects(area: Rect) -> Vec<(Tab, Rect)> {
    let mut x = area.x;
    let mut rects = Vec::with_capacity(Tab::ALL.len());
    for tab in Tab::ALL {
        // The drawn label is padded with one space on each side.
        let width = tab.label().len() as u16 + 2;
        if x + width > area.x + area.width {
            break;
        }
        rects.push((tab, Rect::new(x, area.y, width, area.height.min(1))));
        x += width;
    }
    rects
}

/// Draw the status line, keeping a transient tail message visible at narrow
/// widths by eliding the leading status text instead of clipping the message.
pub fn draw_status(frame: &mut Frame, app: &App, area: Rect) {
    if area.height == 0 {
        return;
    }
    let line = super::status::fit_line(&app.status_text(), usize::from(area.width));
    frame.render_widget(ratatui::widgets::Paragraph::new(line), area);
}

/// Draw the tab row.
pub fn draw_tabs(frame: &mut Frame, app: &App, area: Rect) {
    if area.height == 0 {
        return;
    }
    use ratatui::style::{Modifier, Style};
    use ratatui::text::{Line, Span};
    let mut spans = Vec::new();
    for (tab, _) in tab_rects(area) {
        let style = if tab == app.tab() {
            Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else if !app.tab_enabled(tab) {
            Style::default().add_modifier(Modifier::DIM)
        } else {
            Style::default()
        };
        spans.push(Span::styled(format!(" {} ", tab.label()), style));
    }
    frame.render_widget(ratatui::widgets::Paragraph::new(Line::from(spans)), area);
}

/// Draw the hint row. The SFX hints adapt to the terminal width so common
/// 80-column terminals show every advertised key whole.
pub fn draw_hints(frame: &mut Frame, app: &App, area: Rect) {
    use ratatui::style::{Modifier, Style};
    let text = if app.tab() == Tab::Files {
        if area.width >= 100 {
            "n new song  N new SFX  Enter open  F2 rename  Del delete  F5 refresh  [] tabs  ? help  Ctrl+S save"
        } else {
            "n song N SFX Enter open F2 rename Del delete F5 refresh [] tabs ? help"
        }
    } else if app.sfx.is_some() {
        match app.sfx_ui.focus {
            SfxFocus::Neutral => {
                if area.width >= 100 {
                    "Tab focus neutral  [] tabs  ? help  F5 play  F6 loop  Ctrl+S save  Ctrl+G convert  Ctrl+W close"
                } else {
                    "Tab focus neutral [] tabs ? help F5 play F6 loop Ctrl+G convert Ctrl+W close"
                }
            }
            SfxFocus::Text => {
                if area.width >= 100 {
                    "Tab grid  F5 play  F6 loop  Ctrl+S save  Ctrl+G convert  Alt+\u{2190}/\u{2192} octave  Ctrl+W close  ? types"
                } else {
                    "Tab grid F5 play F6 loop Ctrl+G convert Alt+\u{2190}/\u{2192} octave Ctrl+W close ? types"
                }
            }
            SfxFocus::Grid => {
                if area.width >= 100 {
                    "Tab neutral  F5 play  F6 loop  Ctrl+S save  Ctrl+G convert  Enter cell  ? help  [] tabs"
                } else {
                    "Tab neutral F5 play F6 loop Ctrl+G convert Enter cell ? help [] tabs"
                }
            }
        }
    } else {
        "[/] tabs  Alt+\u{2190}/\u{2192} octave  ? help  Ctrl+S save  Ctrl+N new  Ctrl+Q quit"
    };
    frame.render_widget(
        ratatui::widgets::Paragraph::new(text).style(Style::default().add_modifier(Modifier::DIM)),
        area,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(height: u16) -> ShellLayout {
        ShellLayout::new(Rect::new(0, 0, 100, height))
    }

    #[test]
    fn thirty_rows_and_above_keep_every_row() {
        for height in [30u16, 31, 40] {
            let shell = layout(height);
            assert_eq!(shell.hints.map(|row| row.height), Some(1), "{height}");
            assert_eq!(shell.bar_row.map(|row| row.height), Some(1), "{height}");
            assert_eq!(shell.sharp_row.map(|row| row.height), Some(1));
            assert_eq!(shell.white_row.map(|row| row.height), Some(1));
            assert_eq!(shell.content.height, height - 6);
            assert!(shell.shows_drum_abbreviations());
        }
    }

    #[test]
    fn twenty_nine_rows_drop_only_the_hints() {
        let shell = layout(29);
        assert!(shell.hints.is_none());
        assert_eq!(shell.bar_row.map(|row| row.height), Some(1));
        assert_eq!(shell.sharp_row.map(|row| row.height), Some(1));
        assert_eq!(shell.white_row.map(|row| row.height), Some(1));
        assert_eq!(shell.content.height, 29 - 5);
        assert!(shell.shows_drum_abbreviations());
    }

    #[test]
    fn twenty_eight_rows_keep_the_bar_row_but_drop_drum_abbreviations() {
        let shell = layout(28);
        assert!(shell.hints.is_none());
        assert!(
            shell.bar_row.is_some(),
            "the bar row stays for the range bars"
        );
        assert!(!shell.shows_drum_abbreviations());
        assert_eq!(shell.content.height, 28 - 5);
    }

    #[test]
    fn twenty_seven_and_below_keep_both_key_rows_and_drop_the_bar_row() {
        for height in [27u16, 24, 20] {
            let shell = layout(height);
            assert!(shell.hints.is_none(), "{height}");
            assert!(shell.bar_row.is_none(), "{height}");
            assert_eq!(shell.sharp_row.map(|row| row.height), Some(1), "{height}");
            assert_eq!(shell.white_row.map(|row| row.height), Some(1), "{height}");
            assert_eq!(shell.content.height, height - 4, "{height}");
        }
    }

    #[test]
    fn rows_are_stacked_without_overlap_at_the_minimum() {
        let shell = layout(30);
        assert_eq!(shell.status.y, 0);
        assert_eq!(shell.tabs.y, 1);
        assert_eq!(shell.content.y, 2);
        assert_eq!(shell.bar_row.unwrap().y, 26);
        assert_eq!(shell.sharp_row.unwrap().y, 27);
        assert_eq!(shell.white_row.unwrap().y, 28);
        assert_eq!(shell.hints.unwrap().y, 29);
        assert_eq!(shell.content.bottom(), shell.bar_row.unwrap().y);
    }

    #[test]
    fn tab_rects_fit_all_labels_in_order() {
        let rects = tab_rects(Rect::new(0, 1, 110, 1));
        assert_eq!(rects.len(), Tab::ALL.len());
        assert_eq!(rects[0].0, Tab::Files);
        assert_eq!(rects[5].0, Tab::Sfx);
        #[cfg(windows)]
        assert_eq!(rects[6].0, Tab::Chat);
        #[cfg(not(windows))]
        assert_eq!(rects[4].0, Tab::Export);
        assert!(
            rects
                .windows(2)
                .all(|pair| pair[0].1.right() <= pair[1].1.x)
        );
    }
}
