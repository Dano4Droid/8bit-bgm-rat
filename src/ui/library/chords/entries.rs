//! The Chords entry table and mask strip: loc, kind, repeat target and roles.

use crate::model::chord::{Chord, ChordEntry, ChordMask, Role};
use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::super::super::app::App;
use super::super::LibraryState;
use super::super::edit;
use super::model::{builtin_entry, builtin_mask, end_step, entries_are_valid};
use super::{selected, selected_mut, set_repeat_target};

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
            add_entry(app, state, &chord);
            true
        }
        KeyCode::Delete => {
            delete_entry(app, state, &chord);
            true
        }
        KeyCode::Enter => {
            activate_entry(app, state, &chord);
            true
        }
        KeyCode::Char(' ') => {
            if state.column >= 2 {
                cycle_role(app, state, 1);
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
                let draft = state.loc_draft.unwrap_or(0);
                let value = u32::from(draft) * 10 + digit;
                state.loc_draft = Some(value.min(u32::from(u16::MAX)) as u16);
                return true;
            }
            role_digit(app, state, character)
        }
        KeyCode::Backspace => {
            if state.column == 0 {
                state.loc_draft = Some(0);
                true
            } else if state.column >= 2 {
                set_role(app, state, Role::Unused);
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

fn cycle_role(app: &mut App, state: &mut LibraryState, delta: i32) {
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

fn role_digit(app: &mut App, state: &mut LibraryState, character: char) -> bool {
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

fn set_role(app: &mut App, state: &mut LibraryState, role: Role) {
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

fn activate_entry(app: &mut App, state: &mut LibraryState, chord: &Chord) {
    match state.column {
        0 => {
            if state.loc_draft.is_some() {
                commit_loc(app, state);
            } else {
                state.loc_draft = Some(0);
            }
        }
        1 => toggle_kind(app, state, chord),
        _ => {}
    }
}

fn commit_loc(app: &mut App, state: &mut LibraryState) {
    let Some(value) = state.loc_draft.take() else {
        return;
    };
    let Some(chord) = selected(app, state).cloned() else {
        return;
    };
    if value >= end_step(chord.bars) {
        state.error = Some(format!(
            "step {value} is outside 0..{}",
            end_step(chord.bars)
        ));
        return;
    }
    let mut changed = chord.clone();
    let Some(entry) = changed.entries.get_mut(state.entry) else {
        return;
    };
    entry.loc = value;
    changed.entries.sort_by_key(|entry| entry.loc);
    if !entries_are_valid(&changed) {
        state.error = Some(format!("step {value} leaves an empty or unordered span"));
        return;
    }
    edit::snapshot(app);
    if let Some(target) = selected_mut(app, state) {
        *target = changed;
    }
    app.mark_edited();
    state.error = None;
}

fn toggle_kind(app: &mut App, state: &mut LibraryState, chord: &Chord) {
    let Some(entry) = chord.entries.get(state.entry).cloned() else {
        return;
    };
    let mut changed = chord.clone();
    let Some(target) = changed.entries.get_mut(state.entry) else {
        return;
    };
    if entry.notes.is_some() {
        if state.entry == 0 {
            state.error = Some("a repeat needs an earlier entry".to_owned());
            return;
        }
        target.notes = None;
        target.repeat = Some(0);
        target.base = None;
    } else {
        target.notes = Some(builtin_mask(app));
        target.repeat = None;
        target.base = None;
    }
    if !entries_are_valid(&changed) {
        state.error = Some("that entry kind is not valid here".to_owned());
        return;
    }
    edit::snapshot(app);
    if let Some(target) = selected_mut(app, state) {
        *target = changed;
    }
    app.mark_edited();
    state.error = None;
}

fn add_entry(app: &mut App, state: &mut LibraryState, chord: &Chord) {
    let start_bar = chord
        .entries
        .get(state.entry)
        .map_or(0, |entry| usize::from(entry.loc / 16));
    let mut loc = None;
    for bar in start_bar..usize::from(chord.bars) {
        let candidate = (bar * 16) as u16;
        if !chord.entries.iter().any(|entry| entry.loc == candidate) {
            loc = Some(candidate);
            break;
        }
    }
    let Some(loc) = loc else {
        state.error = Some("no free bar boundary before the progression end".to_owned());
        return;
    };
    let mut changed = chord.clone();
    let new_entry = builtin_entry(app);
    let entry = ChordEntry::notes(loc, new_entry.notes.expect("built-in entry"), None);
    let insert = changed
        .entries
        .iter()
        .position(|candidate| candidate.loc > loc)
        .unwrap_or(changed.entries.len());
    for candidate in &mut changed.entries {
        if let Some(target) = candidate.repeat
            && target >= insert
        {
            candidate.repeat = Some(target + 1);
        }
    }
    changed.entries.insert(insert, entry);
    if !entries_are_valid(&changed) {
        state.error = Some("the new entry would break a span".to_owned());
        return;
    }
    edit::snapshot(app);
    if let Some(target) = selected_mut(app, state) {
        *target = changed;
    }
    app.mark_edited();
    state.entry = insert;
    state.error = None;
}

fn delete_entry(app: &mut App, state: &mut LibraryState, chord: &Chord) {
    if chord.entries.len() <= 1 {
        state.error = Some("a progression needs at least one entry".to_owned());
        return;
    }
    if chord
        .entries
        .iter()
        .any(|entry| entry.repeat == Some(state.entry))
    {
        state.error = Some("another entry repeats this one".to_owned());
        return;
    }
    let mut changed = chord.clone();
    changed.entries.remove(state.entry);
    for candidate in &mut changed.entries {
        if let Some(target) = candidate.repeat
            && target > state.entry
        {
            candidate.repeat = Some(target - 1);
        }
    }
    if !entries_are_valid(&changed) {
        state.error = Some("deleting that entry would break a span".to_owned());
        return;
    }
    edit::snapshot(app);
    if let Some(target) = selected_mut(app, state) {
        *target = changed;
    }
    app.mark_edited();
    state.entry = state.entry.saturating_sub(1);
    state.error = None;
}

pub(crate) fn cycle_mask(app: &mut App, state: &mut LibraryState) {
    if state.row != 2 || state.column < 2 {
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
