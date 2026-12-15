//! The `?` help overlay: a content-area keymap pager.
//!
//! The body is the ordered topic data in [`TOPICS`]; [`super::help_pager`]
//! flows it into pages for the current content rectangle. It is a registry
//! screen, so the whole-shell render test exercises it like any tab and the
//! strip stays visible beneath it.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::widgets::{Block, Paragraph};

use super::App;
use super::help_blocks::{Topic, TopicBlock};
use super::help_pager::pages;

const LINES: [&str; 22] = [
    "Global",
    "  [ / ]            previous / next tab",
    "  ?                toggle this help",
    "  Esc              close an overlay or dialog",
    "  Ctrl+S           save the song",
    "  Ctrl+Shift+S     save as",
    "  Ctrl+N           new song",
    "  Ctrl+Q           quit",
    "  Alt+Left/Right   input octave",
    "",
    "Lists",
    "  Up/Down          move the selection",
    "  Enter            open / confirm",
    "  F2               rename",
    "  Del              delete",
    "  F5               refresh",
    "",
    "Song page",
    "  F2               rename the selected pool pattern",
    "  i               pattern info popup",
    "  p                replace the reference at the arrangement cursor",
    "  Shift+P          insert the pool pattern at the arrangement cursor",
];

/// Draw the help content, recomputing pagination for this frame's rectangle
/// and clamping the stored page when a resize shrank the page count.
pub fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    let inner_width = usize::from(area.width.saturating_sub(2));
    let inner_height = usize::from(area.height.saturating_sub(2));
    let pages = pages(TOPICS, inner_width, inner_height);
    let page_count = pages.len().max(1);
    if app.help_page >= page_count {
        app.help_page = page_count - 1;
    }
    app.help_page_count = page_count;
    let title = if page_count == 1 {
        "Help — keymap".to_owned()
    } else {
        format!(
            "Help — keymap ({}/{}) · ↑/↓ pages",
            app.help_page + 1,
            page_count
        )
    };
    let lines: &[String] = pages.get(app.help_page).map_or(&[], Vec::as_slice);
    frame.render_widget(
        Paragraph::new(lines.join("\n")).block(Block::bordered().title(title)),
        area,
    );
}
