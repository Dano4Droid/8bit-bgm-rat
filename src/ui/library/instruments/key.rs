//! Instrument form keys: key reassignment, wave, sweep and envelope edits.

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::super::super::app::App;
use super::super::super::operations::InstrumentFields;
use super::super::super::operations::library_edit_ops::update_instrument_session;
use super::super::LibraryState;
use super::super::edit;
use super::super::references;
use super::selected;
use crate::model::instrument::{INSTRUMENT_KEY_MAX, INSTRUMENT_KEY_MIN, INSTRUMENT_VELOCITY_MAX};
use crate::model::tone::{TONE_SUSTAIN_MAX, TONE_TIME_MAX, Wave};

pub(crate) fn key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Up => {
            state.row = if state.row == 0 { 7 } else { state.row - 1 };
            state.numstock = 0;
            true
        }
        KeyCode::Down => {
            state.row = (state.row + 1) % 8;
            state.numstock = 0;
            true
        }
        _ => match state.row {
            0 => key_row(app, state, key),
            1 | 2 => false,
            3 => wave_row(app, state, key),
            4 => sweep_row(app, state, key),
            5..=7 => numeric_row(app, state, key),
            _ => false,
        },
    }
}

fn key_row(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    let Some(instrument) = selected(app, state) else {
        return false;
    };
    let current = instrument.key;
    let referenced = references::instrument_key_refs(app.song.as_ref(), current);
    match key.code {
        KeyCode::Left | KeyCode::Right => {
            if !referenced.is_empty() {
                state.error = Some(format!(
                    "key {current:X} is used by {}",
                    referenced.join(", ")
                ));
                return true;
            }
            let delta = if key.code == KeyCode::Left { -1 } else { 1 };
            if let Some(next) = next_free_key(app, current, delta) {
                set_key(app, state, next);
            }
            true
        }
        KeyCode::Char(' ') => {
            edit::audition_instrument(app, instrument.id);
            true
        }
        KeyCode::Char(character) => {
            let Some(value) = character.to_digit(16).map(|value| value as u8) else {
                return false;
            };
            if value == 0 || value > INSTRUMENT_KEY_MAX {
                state.error = Some("a key is one hex digit 1-F".to_owned());
                return true;
            }
            if !referenced.is_empty() {
                state.error = Some(format!(
                    "key {current:X} is used by {}",
                    referenced.join(", ")
                ));
                return true;
            }
            if app
                .library()
                .instruments
                .iter()
                .any(|other| other.id != instrument.id && other.key == value)
            {
                state.error = Some(format!("key {value:X} is already taken"));
                return true;
            }
            set_key(app, state, value);
            true
        }
        _ => false,
    }
}

fn next_free_key(app: &App, current: u8, delta: i32) -> Option<u8> {
    let library = app.library();
    for step in 1..=15 {
        let candidate = current as i32 + delta * step;
        let wrapped = (candidate - 1).rem_euclid(15) + 1;
        let value = wrapped as u8;
        if (INSTRUMENT_KEY_MIN..=INSTRUMENT_KEY_MAX).contains(&value)
            && library.instrument_by_key(value).is_none()
        {
            return Some(value);
        }
    }
    None
}

fn set_key(app: &mut App, state: &mut LibraryState, value: u8) {
    let Some(instrument) = selected(app, state) else {
        return;
    };
    let id = instrument.id;
    edit::begin_edit(app, state);
    if let Err(error) = update_instrument_session(
        app,
        id,
        InstrumentFields {
            key: Some(value),
            ..InstrumentFields::default()
        },
    ) {
        state.error = Some(error.message());
        return;
    }
    edit::touched(app, state);
}

fn wave_row(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Left | KeyCode::Right => {
            let Some(instrument) = selected(app, state) else {
                return false;
            };
            let delta = if key.code == KeyCode::Left { -1 } else { 1 };
            let wave = edit::cycle_wave(instrument.wave, delta);
            write(
                app,
                state,
                InstrumentFields {
                    wave: Some(wave),
                    ..InstrumentFields::default()
                },
            );
            audition(app, state);
            true
        }
        KeyCode::Backspace => {
            write(
                app,
                state,
                InstrumentFields {
                    wave: Some(Wave::Pulse),
                    ..InstrumentFields::default()
                },
            );
            audition(app, state);
            true
        }
        KeyCode::Char(' ') => {
            audition(app, state);
            true
        }
        _ => false,
    }
}

fn sweep_row(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    let Some(instrument) = selected(app, state) else {
        return false;
    };
    match key.code {
        KeyCode::Left => {
            state.column = state.column.saturating_sub(1);
            state.numstock = 0;
            true
        }
        KeyCode::Right => {
            state.column = (state.column + 1).min(instrument.notes.len().saturating_sub(1));
            state.numstock = 0;
            true
        }
        KeyCode::Char('+') => {
            let old_len = instrument.notes.len();
            let note = instrument.notes[state.column.min(old_len - 1)];
            let column = state.column;
            let id = instrument.id;
            let mut notes = instrument.notes.clone();
            notes.insert((column + 1).min(old_len), note);
            edit::begin_edit(app, state);
            let _ = update_instrument_session(
                app,
                id,
                InstrumentFields {
                    notes: Some(notes),
                    ..InstrumentFields::default()
                },
            );
            state.column = (column + 1).min(old_len);
            edit::touched(app, state);
            audition(app, state);
            true
        }
        KeyCode::Delete => {
            if instrument.notes.len() <= 1 {
                state.error = Some("the note sweep needs at least one pitch".to_owned());
                return true;
            }
            let column = state.column;
            let id = instrument.id;
            let mut notes = instrument.notes.clone();
            notes.remove(column.min(notes.len() - 1));
            edit::begin_edit(app, state);
            let _ = update_instrument_session(
                app,
                id,
                InstrumentFields {
                    notes: Some(notes),
                    ..InstrumentFields::default()
                },
            );
            state.column = state.column.saturating_sub(1);
            edit::touched(app, state);
            audition(app, state);
            true
        }
        KeyCode::Backspace => {
            let column = state.column;
            write_note(app, state, column, 0);
            state.numstock = 0;
            true
        }
        KeyCode::Char(' ') => {
            audition(app, state);
            true
        }
        KeyCode::Char(character) => {
            let Some(digit) = character.to_digit(10) else {
                return false;
            };
            let value = edit::accumulate(state.numstock, digit as u8, 59);
            state.numstock = value;
            let column = state.column;
            write_note(app, state, column, value as u8);
            true
        }
        _ => false,
    }
}

fn write_note(app: &mut App, state: &mut LibraryState, column: usize, value: u8) {
    edit::begin_edit(app, state);
    if let Some(instrument) = selected(app, state)
        && column < instrument.notes.len()
    {
        let id = instrument.id;
        let mut notes = instrument.notes.clone();
        notes[column] = value;
        let _ = update_instrument_session(
            app,
            id,
            InstrumentFields {
                notes: Some(notes),
                ..InstrumentFields::default()
            },
        );
    }
    edit::touched(app, state);
    audition(app, state);
}

fn numeric_row(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    let Some(instrument) = selected(app, state) else {
        return false;
    };
    let (value, max) = match state.row {
        5 => (instrument.decay, TONE_TIME_MAX),
        6 => (instrument.sustain, TONE_SUSTAIN_MAX),
        _ => (instrument.velocity, INSTRUMENT_VELOCITY_MAX),
    };
    match key.code {
        KeyCode::Left | KeyCode::Right => {
            let delta = if key.code == KeyCode::Left { -1 } else { 1 };
            let next = (i32::from(value) + delta).clamp(0, i32::from(max)) as u8;
            set_numeric(app, state, next);
            audition(app, state);
            true
        }
        KeyCode::Backspace => {
            set_numeric(app, state, 0);
            audition(app, state);
            true
        }
        KeyCode::Char(' ') => {
            audition(app, state);
            true
        }
        KeyCode::Char(character) => {
            let Some(digit) = character.to_digit(10) else {
                return false;
            };
            let next = edit::accumulate(state.numstock, digit as u8, u32::from(max));
            state.numstock = next;
            set_numeric(app, state, next as u8);
            audition(app, state);
            true
        }
        _ => false,
    }
}

fn set_numeric(app: &mut App, state: &mut LibraryState, value: u8) {
    let row = state.row;
    let fields = match row {
        5 => InstrumentFields {
            decay: Some(value),
            ..InstrumentFields::default()
        },
        6 => InstrumentFields {
            sustain: Some(value),
            ..InstrumentFields::default()
        },
        _ => InstrumentFields {
            velocity: Some(value),
            ..InstrumentFields::default()
        },
    };
    write(app, state, fields);
}

fn write(app: &mut App, state: &mut LibraryState, fields: InstrumentFields) {
    let Some(instrument) = selected(app, state) else {
        return;
    };
    let id = instrument.id;
    edit::begin_edit(app, state);
    if let Err(error) = update_instrument_session(app, id, fields) {
        state.error = Some(error.message());
        return;
    }
    edit::touched(app, state);
}

fn audition(app: &mut App, state: &mut LibraryState) {
    let Some(instrument) = selected(app, state) else {
        return;
    };
    let id = instrument.id;
    app.selected_instrument = Some(id);
    edit::audition_instrument(app, id);
}
