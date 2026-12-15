//! The `bars` row's inline numeric edit.

use crate::model::song::{BARS_MAX, BARS_MIN};
use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::super::super::app::App;
use super::super::LibraryState;
use super::super::edit;
use super::model::change_bars;
use super::{refuse_if_locked, selected, selected_mut};

pub(super) fn bars_key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    if key.code == KeyCode::Esc {
        state.bars_draft = None;
        return true;
    }
    match key.code {
        KeyCode::Up => {
            state.row = 0;
            true
        }
        KeyCode::Down => {
            state.row = 2;
            state.entry = 0;
            true
        }
        KeyCode::Enter => {
            if state.bars_draft.is_some() {
                commit_bars(app, state);
            } else if !refuse_if_locked(app, state) {
                state.bars_draft = Some(0);
            }
            true
        }
        KeyCode::Backspace => {
            if !refuse_if_locked(app, state) {
                state.bars_draft = Some(0);
            }
            true
        }
        KeyCode::Char(character) => {
            let Some(digit) = character.to_digit(10) else {
                return false;
            };
            if refuse_if_locked(app, state) {
                return true;
            }
            let draft = state.bars_draft.unwrap_or(0);
            let value = u32::from(draft) * 10 + digit;
            state.bars_draft = Some(value.min(u32::from(BARS_MAX)) as u16);
            true
        }
        _ => false,
    }
}

fn commit_bars(app: &mut App, state: &mut LibraryState) {
    let Some(draft) = state.bars_draft.take() else {
        return;
    };
    if refuse_if_locked(app, state) {
        return;
    }
    let Some(chord) = selected(app, state).cloned() else {
        return;
    };
    let mut changed = chord.clone();
    match change_bars(&mut changed, draft.max(BARS_MIN)) {
        Ok(()) => {
            edit::snapshot(app);
            if let Some(target) = selected_mut(app, state) {
                target.bars = changed.bars;
            }
            app.mark_edited();
            state.error = None;
        }
        Err(message) => state.error = Some(message),
    }
}
