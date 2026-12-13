//! Terminal wiring for the 8bit BGM rat TUI: setup, event loop skeleton, restore.

#[allow(dead_code)]
mod audio;
#[allow(dead_code)]
mod generator; // consumed from ticket 09 on
#[allow(dead_code)] // consumed from ticket 03 on
mod model;
#[allow(dead_code, unused_imports)] // consumed from ticket 07 on
mod storage;
#[allow(dead_code)] // consumed from ticket 06 on
mod tracker;
mod ui;

use std::io::{self, Stdout, stdout};
use std::panic;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use audio::{Audio, AudioSystem};
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, KeyCode, KeyEvent, KeyEventKind, KeyModifiers,
};
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::crossterm::{cursor::Show, execute};
use ratatui::{Terminal, backend::CrosstermBackend};
type Term = Terminal<CrosstermBackend<Stdout>>;
/// Top-level failure. Everything the binary can fail at today is terminal I/O.
#[derive(Debug, thiserror::Error)]
#[error("terminal I/O failed: {0}")]
pub struct AppError(#[from] io::Error);
/// Restores the terminal exactly once, whether the process exits normally or panics.
struct TerminalGuard {
    restored: Arc<AtomicBool>,
}
impl TerminalGuard {
    fn new() -> Self {
        let restored = Arc::new(AtomicBool::new(false));
        install_panic_hook(Arc::clone(&restored));
        Self { restored }
    }
}
impl Drop for TerminalGuard {
    fn drop(&mut self) {
        restore_once(&self.restored);
    }
}
/// Both cleanups must be attempted even when one fails, or a write error leaves raw mode on.
fn restore_terminal() -> io::Result<()> {
    let raw_mode = disable_raw_mode();
    execute!(stdout(), LeaveAlternateScreen, Show, DisableMouseCapture).and(raw_mode)
}
fn restore_once(restored: &AtomicBool) {
    if !restored.swap(true, Ordering::SeqCst) {
        let _ = restore_terminal();
    }
}
fn install_panic_hook(restored: Arc<AtomicBool>) {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        restore_once(&restored);
        previous(info);
    }));
}
fn setup_terminal() -> io::Result<Term> {
    enable_raw_mode()?;
    execute!(stdout(), EnterAlternateScreen, EnableMouseCapture)?;
    Terminal::new(CrosstermBackend::new(stdout()))
}
fn event_loop(terminal: &mut Term, audio: &mut AudioSystem) -> io::Result<()> {
    terminal.draw(ui::draw)?;
    loop {
        if !event::poll(Duration::from_millis(16))? {
            if audio.position().is_some() {
                terminal.draw(ui::draw)?;
            }
            continue;
        }
        match event::read()? {
            event::Event::Key(key) if key.kind == KeyEventKind::Press && is_quit(&key) => {
                return Ok(());
            }
            _ => {}
        }
        terminal.draw(ui::draw)?;
    }
}
/// `Ctrl+Q` quits, per the spec keymap.
fn is_quit(key: &KeyEvent) -> bool {
    key.code == KeyCode::Char('q') && key.modifiers.contains(KeyModifiers::CONTROL)
}
fn main() -> Result<(), AppError> {
    let _guard = TerminalGuard::new();
    let mut audio = audio::init();
    let mut terminal = setup_terminal()?;
    Ok(event_loop(&mut terminal, &mut audio)?)
}
