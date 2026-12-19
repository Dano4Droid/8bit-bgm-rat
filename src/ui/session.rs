//! The terminal event loop: poll, dispatch, redraw and tick transient state.

use std::io;
use std::time::Duration;

use ratatui::Terminal;
use ratatui::backend::Backend;
use ratatui::crossterm::event::{self, Event};

use super::app::{App, Control};

/// Run the terminal loop: poll for input, redraw and tick transient state.
pub fn run<B: Backend<Error = io::Error>>(
    terminal: &mut Terminal<B>,
    app: &mut App,
) -> io::Result<()> {
    terminal.draw(|frame| app.draw(frame))?;
    loop {
        // API jobs and chat-runner events drain on every iteration —
        // before and after event handling and inside `tick` — so
        // continuous input can never starve a waiting server thread
        // (ticket 03) or a streaming agent run (ticket 08).
        app.drain_api_requests();
        app.drain_chat_events();
        if !event::poll(Duration::from_millis(16))? {
            app.tick();
            if app.animating() {
                terminal.draw(|frame| app.draw(frame))?;
            }
            continue;
        }
        match event::read()? {
            Event::Key(key) => {
                if app.handle_key(key) == Control::Quit {
                    app.stop_api();
                    return Ok(());
                }
            }
            Event::Mouse(mouse) => app.handle_mouse(mouse),
            Event::Paste(text) => app.handle_paste(&text),
            _ => {}
        }
        app.drain_api_requests();
        app.drain_chat_events();
        terminal.draw(|frame| app.draw(frame))?;
    }
}
