//! Tracker grid editing: cursor movement and note/drum/rest/hold entry.
//!
//! Range, copy/paste/delete and pattern actions live in their own modules; this one owns
//! the cursor and the cell writes that begin or clear a lane.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

mod edit;

use crate::model::note::{DrumKey, LaneNote};
use crate::model::song::PATTERN_STEPS;
use crate::model::step::Lane;

use self::edit::{backspace, write_lane_note};
use super::super::app::App;
use super::{TRACKER_ROWS, close, current_lane_tone, range};

/// The candidate note letters of the one-octave palette, top to bottom.
const NOTE_KEYS: [(char, u8); 12] = [
    ('c', 0),
    ('f', 1),
    ('v', 2),
    ('g', 3),
    ('b', 4),
    ('n', 5),
    ('j', 6),
    ('m', 7),
    ('k', 8),
    (',', 9),
    ('l', 10),
    ('.', 11),
];

fn note_pitch(code: KeyCode) -> Option<u8> {
    let KeyCode::Char(character) = code else {
        return None;
    };
    let lower = character.to_ascii_lowercase();
    NOTE_KEYS
        .iter()
        .find(|(key, _)| *key == lower)
        .map(|(_, pitch)| *pitch)
}

fn hex_key(code: KeyCode) -> Option<u8> {
    let KeyCode::Char(character) = code else {
        return None;
    };
    let value = character.to_digit(16)?;
    u8::try_from(value)
        .ok()
        .filter(|value| (1..=15).contains(value))
}

fn moved_step(step: usize, delta: i32) -> usize {
    (step as i32 + delta).rem_euclid(TRACKER_ROWS as i32) as usize
}

fn moved_column(column: usize, delta: i32) -> usize {
    (column as i32 + delta).rem_euclid(5) as usize
}

/// Handle a tracker grid key.
pub(crate) fn key(app: &mut App, key: KeyEvent) -> bool {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return control_key(app, key);
    }
    if key.code == KeyCode::F(8) {
        toggle_range(app);
        return true;
    }
    match key.code {
        KeyCode::Esc => {
            close(app);
            true
        }
        KeyCode::Tab => {
            super::tone::open(app);
            true
        }
        KeyCode::Char(';') | KeyCode::Char('@') => {
            super::params::open(app);
            true
        }
        KeyCode::Up => {
            move_cursor(app, 0, -1);
            true
        }
        KeyCode::Down => {
            move_cursor(app, 0, 1);
            true
        }
        KeyCode::Left => {
            move_cursor(app, -1, 0);
            true
        }
        KeyCode::Right => {
            move_cursor(app, 1, 0);
            true
        }
        KeyCode::Enter => {
            app.toggle_tracker_transport();
            true
        }
        KeyCode::Char(' ') => {
            write_hold(app);
            true
        }
        KeyCode::Backspace => {
            backspace(app);
            true
        }
        KeyCode::Char('-') | KeyCode::Char('r') | KeyCode::Char('R') => {
            write_rest(app);
            true
        }
        KeyCode::Char('o') | KeyCode::Char('O') => {
            range::transpose(app, 1);
            true
        }
        KeyCode::Char('i') | KeyCode::Char('I') => {
            range::transpose(app, -1);
            true
        }
        KeyCode::Char(character) if key.modifiers.contains(KeyModifiers::SHIFT) => {
            if character.eq_ignore_ascii_case(&'s') {
                toggle_range(app);
                true
            } else {
                false
            }
        }
        KeyCode::Char(_) => {
            let on_drums = app
                .tracker
                .as_ref()
                .is_some_and(|tracker| tracker.cursor_lane() == Some(Lane::Drums));
            if on_drums && let Some(hex) = hex_key(key.code) {
                return write_drum(app, hex);
            }
            if let Some(pitch) = note_pitch(key.code) {
                write_note(app, pitch);
                true
            } else if let Some(hex) = hex_key(key.code) {
                write_drum(app, hex)
            } else {
                false
            }
        }
        _ => false,
    }
}

fn control_key(app: &mut App, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Enter => {
            toggle_start_row(app);
            true
        }
        KeyCode::Char('c') | KeyCode::Char('C') => {
            range::copy(app);
            true
        }
        KeyCode::Char('v') | KeyCode::Char('V') => {
            range::paste(app);
            true
        }
        KeyCode::Char('o') | KeyCode::Char('O') => {
            range::transpose(app, 1);
            true
        }
        KeyCode::Char('i') | KeyCode::Char('I') => {
            range::transpose(app, -1);
            true
        }
        KeyCode::Char('r') | KeyCode::Char('R') => {
            if let Some(id) = app.tracker.as_ref().map(|tracker| tracker.pattern_id) {
                super::super::pattern_actions::regenerate_tracker(
                    app,
                    id,
                    key.modifiers.contains(KeyModifiers::SHIFT),
                );
            }
            true
        }
        KeyCode::Char('e') | KeyCode::Char('E') => {
            super::super::regeneration::open_tracker_pattern(app);
            true
        }
        KeyCode::Char('b') | KeyCode::Char('B') => {
            if let Some(id) = app.tracker.as_ref().map(|tracker| tracker.pattern_id) {
                super::super::pattern_actions::rebuild(app, id);
            }
            true
        }
        KeyCode::Char('k') | KeyCode::Char('K') => {
            super::spans::open(app);
            true
        }
        KeyCode::Up | KeyCode::Down => {
            bar_start(app);
            true
        }
        KeyCode::Char('z') | KeyCode::Char('Z') => {
            app.undo();
            true
        }
        KeyCode::Char('y') | KeyCode::Char('Y') => {
            app.redo();
            true
        }
        _ => false,
    }
}

fn move_cursor(app: &mut App, column_delta: i32, step_delta: i32) {
    let Some(tracker) = app.tracker.as_mut() else {
        return;
    };
    if column_delta != 0 {
        tracker.column = moved_column(tracker.column, column_delta);
    }
    if step_delta != 0 {
        tracker.cursor_step = moved_step(tracker.cursor_step, step_delta);
    }
    if let Some(tone) = current_lane_tone(app) {
        app.tracker_lane_tone = Some(tone);
    }
}

fn toggle_range(app: &mut App) {
    let Some(tracker) = app.tracker.as_mut() else {
        return;
    };
    tracker.range_anchor = match tracker.range_anchor {
        Some(_) => None,
        None => Some((tracker.column, tracker.cursor_step)),
    };
}

fn toggle_start_row(app: &mut App) {
    let Some(tracker) = app.tracker.as_mut() else {
        return;
    };
    if tracker.cursor_step >= PATTERN_STEPS {
        return;
    }
    tracker.start_row = if tracker.start_row == Some(tracker.cursor_step) {
        None
    } else {
        Some(tracker.cursor_step)
    };
    tracker.range_anchor = None;
}

fn write_note(app: &mut App, pitch_class: u8) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    if app.is_playing() || tracker.range_anchor.is_some() {
        return;
    }
    let note = app
        .input_octave
        .saturating_mul(12)
        .saturating_add(pitch_class);
    if note > 59 {
        return;
    }
    let Some(lane) = tracker.cursor_lane() else {
        app.audition(note);
        return;
    };
    if lane == Lane::Drums {
        return;
    }
    let step = tracker.cursor_step;
    if step >= PATTERN_STEPS {
        return;
    }
    if !write_lane_note(app, lane, step, LaneNote::Pitch(note)) {
        return;
    }
    app.audition(note);
    advance(app, 1);
}

fn write_drum(app: &mut App, hex: u8) -> bool {
    let Some(tracker) = app.tracker.as_ref() else {
        return false;
    };
    if app.is_playing() || tracker.range_anchor.is_some() {
        return true;
    }
    let Some(song) = app.song.as_ref() else {
        return true;
    };
    let Some(instrument) = song.libraries.instrument_by_key(hex) else {
        return true;
    };
    let instrument_id = instrument.id;
    if tracker.cursor_lane().is_none() {
        let tone = current_lane_tone(app).unwrap_or(0);
        app.audio.preview_instrument(hex, instrument_id, tone);
        return true;
    }
    if tracker.cursor_lane() != Some(Lane::Drums) {
        return true;
    }
    let Some(key) = DrumKey::new(hex) else {
        return true;
    };
    let step = tracker.cursor_step;
    if step >= PATTERN_STEPS {
        return true;
    }
    if !write_lane_note(app, Lane::Drums, step, LaneNote::DrumKey(key)) {
        return true;
    }
    let tone = current_lane_tone(app).unwrap_or(0);
    app.audio.preview_instrument(hex, instrument_id, tone);
    advance(app, 1);
    true
}

fn write_rest(app: &mut App) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    if app.is_playing() || tracker.range_anchor.is_some() {
        return;
    }
    let Some(lane) = tracker.cursor_lane() else {
        return;
    };
    let step = tracker.cursor_step;
    if step >= PATTERN_STEPS {
        return;
    }
    if write_lane_note(app, lane, step, LaneNote::Rest) {
        advance(app, 1);
    }
}

fn write_hold(app: &mut App) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    let Some(lane) = tracker.cursor_lane() else {
        advance(app, 1);
        return;
    };
    let step = tracker.cursor_step;
    if step >= PATTERN_STEPS {
        return;
    }
    if write_lane_note(app, lane, step, LaneNote::Hold) {
        advance(app, 1);
    }
}

pub(super) fn advance(app: &mut App, delta: i32) {
    let Some(tracker) = app.tracker.as_mut() else {
        return;
    };
    let step = tracker.cursor_step;
    tracker.cursor_step = if delta > 0 {
        if step >= PATTERN_STEPS - 1 {
            step
        } else {
            (step + delta as usize).min(PATTERN_STEPS - 1)
        }
    } else {
        moved_step(step, delta)
    };
}

fn bar_start(app: &mut App) {
    if let Some(tracker) = app.tracker.as_mut() {
        tracker.cursor_step = 0;
    }
}
