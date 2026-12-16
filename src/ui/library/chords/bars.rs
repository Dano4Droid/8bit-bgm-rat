//! The `bars` row's inline numeric edit.

use crate::model::song::{BARS_MAX, BARS_MIN};
use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::super::super::app::App;
use super::super::super::operations::{OperationRequest, execute};
use super::super::LibraryState;
use super::{refuse_if_locked, selected};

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
    let Some(chord) = selected(app, state) else {
        return;
    };
    let id = chord.id;
    match execute(
        app,
        OperationRequest::SetChordBars {
            id,
            bars: draft.max(BARS_MIN),
        },
    ) {
        Ok(_) => state.error = None,
        Err(error) => state.error = Some(error.message()),
    }
}
