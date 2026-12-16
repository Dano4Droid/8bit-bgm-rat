//! The Chords entry table: loc, kind and repeat target. Mask-role writes
//! live in [`super::mask`].

use crate::model::chord::{Chord, Role};
use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::super::super::app::App;
use super::super::super::operations::{OperationOutput, OperationRequest, execute};
use super::super::LibraryState;
use super::super::edit;
use super::mask;
use super::{refuse_if_locked, selected, set_repeat_target};

pub(super) fn entries_key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    if key.code == KeyCode::Esc {
        state.loc_draft = None;
        return true;
    }
    let Some(chord) = selected(app, state).cloned() else {
        return false;
    };
    match key.code {
        KeyCode::Up => {
            if state.entry == 0 {
                state.row = 1;
            } else {
                state.entry -= 1;
            }
            edit::leave_name_row(state);
            state.numstock = 0;
            true
        }
        KeyCode::Down => {
            state.entry = (state.entry + 1).min(chord.entries.len().saturating_sub(1));
            state.numstock = 0;
            true
        }
        KeyCode::Left => move_column(app, state, &chord, -1),
        KeyCode::Right => move_column(app, state, &chord, 1),
        KeyCode::Char('a') | KeyCode::Char('A') => {
            add_entry(app, state);
            true
        }
        KeyCode::Delete => {
            delete_entry(app, state);
            true
        }
        KeyCode::Enter => {
            activate_entry(app, state);
            true
        }
        KeyCode::Char(' ') => {
            if state.column >= 2 {
                mask::cycle_role(app, state, 1);
                true
            } else {
                false
            }
        }
        KeyCode::Char(character) => {
            if state.column == 0
                && let Some(digit) = character.to_digit(10)
                && state.loc_draft.is_some()
            {
                if refuse_if_locked(app, state) {
                    return true;
                }
                let draft = state.loc_draft.unwrap_or(0);
                let value = u32::from(draft) * 10 + digit;
                state.loc_draft = Some(value.min(u32::from(u16::MAX)) as u16);
                return true;
            }
            mask::role_digit(app, state, character)
        }
        KeyCode::Backspace => {
            if state.column == 0 {
                if !refuse_if_locked(app, state) {
                    state.loc_draft = Some(0);
                }
                true
            } else if state.column >= 2 {
                mask::set_role(app, state, Role::Unused);
                true
            } else {
                true
            }
        }
        _ => false,
    }
}

fn move_column(app: &mut App, state: &mut LibraryState, chord: &Chord, delta: i32) -> bool {
    let max = if chord
        .entries
        .get(state.entry)
        .is_some_and(|entry| entry.notes.is_some())
    {
        13
    } else {
        1
    };
    if state.column == 1
        && delta != 0
        && chord
            .entries
            .get(state.entry)
            .is_some_and(|entry| entry.repeat.is_some())
    {
        return cycle_repeat(app, state, delta);
    }
    let next = state.column as i32 + delta;
    if next < 0 || next > max {
        return false;
    }
    state.column = next as usize;
    true
}

fn cycle_repeat(app: &mut App, state: &mut LibraryState, delta: i32) -> bool {
    let Some(chord) = selected(app, state).cloned() else {
        return false;
    };
    let Some(entry) = chord.entries.get(state.entry) else {
        return false;
    };
    let Some(current) = entry.repeat else {
        return false;
    };
    let count = state.entry;
    if count == 0 {
        return false;
    }
    let next = (current as i32 + delta).rem_euclid(count as i32) as usize;
    set_repeat_target(app, state, next);
    true
}

fn activate_entry(app: &mut App, state: &mut LibraryState) {
    match state.column {
        0 => {
            if state.loc_draft.is_some() {
                commit_loc(app, state);
            } else if !refuse_if_locked(app, state) {
                state.loc_draft = Some(0);
            }
        }
        1 => toggle_kind(app, state),
        _ => {}
    }
}

fn commit_loc(app: &mut App, state: &mut LibraryState) {
    let Some(value) = state.loc_draft.take() else {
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
        OperationRequest::SetChordEntryLoc {
            id,
            index: state.entry,
            loc: value,
        },
    ) {
        Ok(_) => state.error = None,
        Err(error) => state.error = Some(error.message()),
    }
}

fn toggle_kind(app: &mut App, state: &mut LibraryState) {
    if refuse_if_locked(app, state) {
        return;
    }
    let Some(chord) = selected(app, state) else {
        return;
    };
    let id = chord.id;
    match execute(
        app,
        OperationRequest::ToggleChordEntryKind {
            id,
            index: state.entry,
        },
    ) {
        Ok(_) => state.error = None,
        Err(error) => state.error = Some(error.message()),
    }
}

fn add_entry(app: &mut App, state: &mut LibraryState) {
    if refuse_if_locked(app, state) {
        return;
    }
    let Some(chord) = selected(app, state) else {
        return;
    };
    let id = chord.id;
    match execute(
        app,
        OperationRequest::AddChordEntry {
            id,
            at_index: state.entry,
        },
    ) {
        Ok(OperationOutput::ChordEntryAdded { index, .. }) => {
            state.entry = index;
            state.error = None;
        }
        Ok(_) => {}
        Err(error) => state.error = Some(error.message()),
    }
}

fn delete_entry(app: &mut App, state: &mut LibraryState) {
    if refuse_if_locked(app, state) {
        return;
    }
    let Some(chord) = selected(app, state) else {
        return;
    };
    let id = chord.id;
    match execute(
        app,
        OperationRequest::DeleteChordEntry {
            id,
            index: state.entry,
        },
    ) {
        Ok(_) => {
            state.entry = state.entry.saturating_sub(1);
            state.error = None;
        }
        Err(error) => state.error = Some(error.message()),
    }
}
