//! The tracker params popup (`;` / `@`): step timing, layout and lane controls.
//!
//! The popup writes overrides only: the control rows write the step's own timing or the
//! pattern's layout override, never the song defaults. One undo snapshot covers a popup
//! session.

mod draw;
mod edit;

use ratatui::crossterm::event::{KeyCode, KeyEvent};

pub(crate) use draw::draw;

use super::super::app::App;

/// Open params-popup state.
#[derive(Debug, Clone, Copy, Default)]
pub struct ParamsState {
    pub row: usize,
    /// Whether the session already pushed its one undo snapshot.
    pub pushed: bool,
    /// Digits accumulated for the focused numeric field.
    pub numstock: u32,
}

pub(crate) fn open(app: &mut App) {
    if let Some(tracker) = app.tracker.as_mut() {
        let row = if tracker.column == 0 { 2 } else { 1 };
        tracker.params = Some(ParamsState {
            row,
            ..ParamsState::default()
        });
        tracker.range_anchor = None;
    }
}

pub(crate) fn key(app: &mut App, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Esc | KeyCode::Enter | KeyCode::Char(';') | KeyCode::Char('@') => {
            if let Some(tracker) = app.tracker.as_mut() {
                tracker.params = None;
            }
        }
        KeyCode::Tab => {
            if let Some(tracker) = app.tracker.as_mut() {
                tracker.params = None;
            }
            super::tone::open(app);
        }
        KeyCode::Up | KeyCode::Down => {
            let count = row_count(app);
            let delta = if key.code == KeyCode::Up { -1 } else { 1 };
            if let Some(params) = app
                .tracker
                .as_mut()
                .and_then(|tracker| tracker.params.as_mut())
            {
                params.row = (params.row as i32 + delta).rem_euclid(count as i32) as usize;
                params.numstock = 0;
            }
        }
        KeyCode::Left | KeyCode::Right => {
            let delta = if key.code == KeyCode::Left { -1 } else { 1 };
            edit::adjust(app, delta);
        }
        KeyCode::Backspace => edit::clear_field(app),
        KeyCode::Char(character) => {
            if let Some(digit) = character.to_digit(10) {
                edit::accumulate(app, digit);
            }
        }
        _ => {}
    }
    true
}

fn row_count(app: &App) -> usize {
    if app
        .tracker
        .as_ref()
        .is_some_and(|tracker| tracker.column == 0)
    {
        4
    } else {
        3
    }
}

pub(super) fn ensure_push(app: &mut App) {
    let needed = app
        .tracker
        .as_ref()
        .is_some_and(|tracker| tracker.params.is_some_and(|params| !params.pushed));
    if needed {
        app.push_undo();
    }
    if needed
        && let Some(params) = app
            .tracker
            .as_mut()
            .and_then(|tracker| tracker.params.as_mut())
    {
        params.pushed = true;
    }
}
