//! The `?` help overlay: a content-area keymap list.
//!
//! It is a registry screen, so the whole-shell render test exercises it like any tab and
//! the strip stays visible beneath it.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::widgets::{Block, Paragraph};

use super::App;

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

/// Draw the help content.
pub fn draw(_app: &mut App, frame: &mut Frame, area: Rect) {
    let lines: Vec<&str> = LINES.to_vec();
    frame.render_widget(
        Paragraph::new(lines.join("\n")).block(Block::bordered().title("Help — keymap")),
        area,
    );
}
