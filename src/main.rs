//! Terminal wiring for the 8bit BGM rat TUI: setup, guard, restore and the module list.
//!
//! Everything the app does lives behind `ui::run`; this file only prepares the terminal
//! and the injected audio handle, then hands over.

#[allow(dead_code)] // play/stop arrive with the transport in ticket 08
mod audio;
#[allow(dead_code)] // consumed from ticket 09 on
mod generator;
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

use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::crossterm::{cursor::Show, event::EnableMouseCapture};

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
    execute!(
        stdout(),
        LeaveAlternateScreen,
        Show,
        ratatui::crossterm::event::DisableMouseCapture
    )
    .and(raw_mode)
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

fn main() -> Result<(), AppError> {
    let _guard = TerminalGuard::new();
    let audio = audio::init();
    let directory = std::env::current_dir()?;
    let mut app = ui::App::new(Box::new(audio), directory);
    let mut terminal = setup_terminal()?;
    Ok(ui::run(&mut terminal, &mut app)?)
}
