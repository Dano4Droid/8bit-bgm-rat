//! Shell, page and input tests, split by seam.

mod behaviour;
mod generator;
mod input;
mod library;
mod library_preview;
mod pages;
mod shell_render;
mod song;
mod tracker;

use std::path::Path;

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use tempfile::TempDir;

use super::App;
use crate::ui::test_support::{CallLog, RecordingAudio};

/// A temp-directory app with a recording backend.
pub fn app() -> (TempDir, App, CallLog) {
    let directory = tempfile::tempdir().expect("temp dir");
    let (audio, log) = RecordingAudio::new();
    let app = App::new(Box::new(audio), directory.path());
    (directory, app, log)
}

pub fn press(app: &mut App, code: KeyCode) {
    app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
}

pub fn press_with(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
    app.handle_key(KeyEvent::new(code, modifiers));
}

pub fn click(app: &mut App, column: u16, row: u16) {
    app.handle_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    });
}

pub fn wheel(app: &mut App, column: u16, row: u16, down: bool) {
    app.handle_mouse(MouseEvent {
        kind: if down {
            MouseEventKind::ScrollDown
        } else {
            MouseEventKind::ScrollUp
        },
        column,
        row,
        modifiers: KeyModifiers::NONE,
    });
}

/// Type a string into the open text dialog, then commit with Enter.
pub fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
    press(app, KeyCode::Enter);
}

/// Save a fresh built-in song under `name` in `directory`.
pub fn seed_song(directory: &Path, name: &str) {
    let (audio, _) = RecordingAudio::new();
    let mut app = App::new(Box::new(audio), directory);
    app.new_song();
    assert!(app.save_to(name, None));
}

/// Replace a prefilled text field's value, then commit.
pub fn retype(app: &mut App, text: &str) {
    press(app, KeyCode::Home);
    for _ in 0..20 {
        press(app, KeyCode::Delete);
    }
    type_text(app, text);
}
