//! The Chords mask strip: cycling and setting one note role, with the
//! resulting base adjustment. Every write goes through [`set_role`], the
//! single lock-guarded mutation point for mask edits.

use crate::model::chord::{ChordMask, Role};

use super::super::super::app::App;
use super::super::super::operations::chord_ops::set_chord_entry_role_session;
use super::super::LibraryState;
use super::super::edit;
use super::{refuse_if_locked, selected};

pub(super) fn cycle_role(app: &mut App, state: &mut LibraryState, delta: i32) {
    if refuse_if_locked(app, state) {
        return;
    }
    let order = [
        Role::Unused,
        Role::Tone,
        Role::Required,
        Role::Extension,
        Role::Root,
    ];
    let Some(mask) = selected_mask(app, state) else {
        return;
    };
    let current = mask.role((state.column - 2) as u8).unwrap_or(Role::Unused);
    let index = order.iter().position(|role| *role == current).unwrap_or(0);
    let next = order[(index as i32 + delta).rem_euclid(order.len() as i32) as usize];
    set_role(app, state, next);
}

pub(super) fn role_digit(app: &mut App, state: &mut LibraryState, character: char) -> bool {
    if state.column < 2 {
        return false;
    }
    let role = match character {
        '0' => Some(Role::Unused),
        '1' => Some(Role::Required),
        '3' => Some(Role::Tone),
        '9' => Some(Role::Extension),
        '2' | 'r' | 'R' => Some(Role::Root),
        _ => None,
    };
    match role {
        Some(role) => {
            set_role(app, state, role);
            true
        }
        None => false,
    }
}

fn selected_mask(app: &App, state: &LibraryState) -> Option<ChordMask> {
    selected(app, state)?.entries.get(state.entry)?.notes
}

pub(super) fn set_role(app: &mut App, state: &mut LibraryState, role: Role) {
    if refuse_if_locked(app, state) {
        return;
    }
    let Some(chord) = selected(app, state) else {
        return;
    };
    let Some(entry) = chord.entries.get(state.entry) else {
        return;
    };
    if entry.notes.is_none() {
        return;
    }
    let cell = state.column.saturating_sub(2);
    if cell >= crate::model::chord::CHORD_MASK_LEN {
        return;
    }
    let id = chord.id;
    edit::begin_edit(app, state);
    let _ = set_chord_entry_role_session(app, id, state.entry, cell, role);
    edit::touched(app, state);
}
pub(crate) fn cycle_mask(app: &mut App, state: &mut LibraryState) {
    if state.row != 2 || state.column < 2 {
        return;
    }
    if refuse_if_locked(app, state) {
        return;
    }
    let Some(mask) = selected_mask(app, state) else {
        return;
    };
    let current = mask.role((state.column - 2) as u8).unwrap_or(Role::Unused);
    let next = match current {
        Role::Unused => Role::Tone,
        Role::Tone => Role::Required,
        _ => Role::Unused,
    };
    set_role(app, state, next);
}
