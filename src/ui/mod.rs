//! Shell rendering. The tab/status/strip layout arrives in later tickets; for now the
//! shell draws an empty frame, which keeps the draw seam testable without a TTY.

use ratatui::Frame;
use ratatui::widgets::Clear;

/// Draw the whole shell into `frame`. The shell state parameter is added in ticket 07.
pub fn draw(frame: &mut Frame) {
    frame.render_widget(Clear, frame.area());
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn empty_frame_renders_blank_without_terminal_or_audio() {
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("test terminal");
        terminal.draw(super::draw).expect("draw empty frame");
        let buffer = terminal.backend().buffer();
        assert!(buffer.content().iter().all(|cell| cell.symbol() == " "));
    }
}
