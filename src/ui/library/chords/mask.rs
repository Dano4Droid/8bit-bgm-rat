//! The Chords mask strip: cycling and setting one note role, with the
//! resulting base adjustment. Every write goes through [`set_role`], the
//! single lock-guarded mutation point for mask edits.

use crate::model::chord::{ChordMask, Role};

use super::super::super::app::App;
use super::super::LibraryState;
use super::super::edit;
use super::{refuse_if_locked, selected, selected_mut};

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
    let Some(chord) = selected(app, state).cloned() else {
        return;
    };
    let Some(entry) = chord.entries.get(state.entry).cloned() else {
        return;
    };
    let Some(mask) = entry.notes else {
        return;
    };
    let index = state.column.saturating_sub(2);
    let mut roles = mask.roles();
    if index >= roles.len() {
        return;
    }
    roles[index] = role;
    let text: String = roles
        .iter()
        .map(|role| match role {
            Role::Unused => '0',
            Role::Required => '1',
            Role::Root => '2',
            Role::Tone => '3',
            Role::Extension => '9',
        })
        .collect();
    let Ok(mask) = ChordMask::parse(&text) else {
        return;
    };
    let mut base = entry.base;
    if role != Role::Root {
        let derived: Vec<u8> = roles
            .iter()
            .enumerate()
            .filter(|(_, candidate)| **candidate == Role::Root)
            .map(|(index, _)| index as u8)
            .collect();
        if base.is_some_and(|base| !derived.contains(&base)) {
            base = derived.last().copied();
        }
    }
    edit::begin_edit(app, state);
    if let Some(target) = selected_mut(app, state)
        && let Some(entry) = target.entries.get_mut(state.entry)
    {
        entry.notes = Some(mask);
        entry.repeat = None;
        entry.base = base;
    }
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
