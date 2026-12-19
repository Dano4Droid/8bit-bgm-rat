//! The full-screen Regeneration overlay: a keyboard-only form over the Song
//! page for a fixed regeneration target.
//!
//! `↑`/`↓` move with auto-scroll, `←`/`→` cycle optional rows including the
//! `unchanged` sentinel, `Enter` toggles booleans/freeze rows and runs action
//! rows, digits type the optional seed (`Backspace` pops a digit, `Delete`
//! clears), `Ctrl+S` toggles the seed between the pattern's existing seed and
//! blank, and `Backspace`/`Delete` reset override/freeze rows. Editing any
//! field clears the inline error and prior result block.

mod actions;
mod form;
mod render;

mod state;
mod tracker;

pub(crate) use form::{RegenerationTarget, Row};
pub(crate) use state::{
    RegenerationOrigin, RegenerationResult, RegenerationState, RetainedRegeneration,
};
pub(crate) use tracker::{open as open_tracker_pattern, quick_request as tracker_quick_request};

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;

use crate::model::ids::PatternId;

use super::app::{ActiveOverlay, App};

/// Open the overlay for a pool pattern, capturing its identity and name.
pub(crate) fn open_pattern(app: &mut App, pattern_id: PatternId) {
    let Some(name) = app
        .song
        .as_ref()
        .and_then(|song| song.pattern(pattern_id))
        .map(|pattern| pattern.name.clone())
    else {
        return;
    };
    let target = RegenerationTarget::Pattern { pattern_id, name };
    app.regeneration = Some(RegenerationState::new(target, RegenerationOrigin::Song));
}

/// Open the overlay for the selected pool pattern, if there is one.
pub(crate) fn open_selected_pool(app: &mut App) {
    if let Some(id) = app.selected_pool() {
        open_pattern(app, id);
    }
}

/// Open the overlay for one arrangement slot, capturing the source pattern id
/// and name it currently references.
fn open_slot(app: &mut App, slot: usize) {
    let Some((pattern_id, name)) = app.song.as_ref().and_then(|song| {
        let pattern_id = *song.arrangement.get(slot)?;
        let pattern = song.pattern(pattern_id)?;
        Some((pattern_id, pattern.name.clone()))
    }) else {
        return;
    };
    let target = RegenerationTarget::ArrangementSlot {
        slot,
        pattern_id,
        name,
    };
    app.regeneration = Some(RegenerationState::new(target, RegenerationOrigin::Song));
}

/// Open the overlay for the selected arrangement slot, if there is one.
pub(crate) fn open_selected_slot(app: &mut App) {
    let slot = app.arrangement_selection;
    open_slot(app, slot);
}

/// Close the overlay with no song side effects. A Tracker-originated overlay
/// stores its form under the original pattern id only while the Tracker is
/// still open on that same pattern; otherwise the values are discarded rather
/// than written to a different pattern.
pub(crate) fn close(app: &mut App) {
    let Some(state) = app.regeneration.take() else {
        return;
    };
    tracker::retain_on_close(app, state);
}

/// Whether a key is plain Control+S (lowercase `s`, no Shift), the overlay
/// seed-freeze toggle.
pub(crate) fn is_seed_toggle_key(key: KeyEvent) -> bool {
    key.code == KeyCode::Char('s')
        && key.modifiers.contains(KeyModifiers::CONTROL)
        && !key.modifiers.contains(KeyModifiers::SHIFT)
}

/// Whether the active Regeneration overlay handles `key` as its seed toggle.
pub(crate) fn handles_seed_toggle(app: &App, key: KeyEvent) -> bool {
    app.active_overlay() == ActiveOverlay::Regeneration && is_seed_toggle_key(key)
}

/// Dispatch one key press while the overlay is open; it owns content input.
pub(crate) fn key(app: &mut App, key: KeyEvent) -> bool {
    if app.regeneration.is_none() {
        return false;
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        if is_seed_toggle_key(key) {
            toggle_existing_seed(app);
        }
        return true;
    }
    match key.code {
        KeyCode::Esc => close(app),
        KeyCode::Up => move_row(app, -1),
        KeyCode::Down => move_row(app, 1),
        KeyCode::Left => cycle_row(app, -1),
        KeyCode::Right => cycle_row(app, 1),
        KeyCode::Enter => activate(app),
        KeyCode::Backspace => backspace_row(app),
        KeyCode::Delete => delete_row(app),
        KeyCode::Char(character) => {
            if let Some(digit) = character.to_digit(10) {
                type_digit(app, digit as u8);
            }
        }
        _ => {}
    }
    true
}

fn move_row(app: &mut App, delta: i32) {
    let Some(state) = app.regeneration.as_mut() else {
        return;
    };
    let count = state.rows().len() as i32;
    state.row = (state.row as i32 + delta).rem_euclid(count) as usize;
}

fn cycle_row(app: &mut App, delta: i32) {
    if app.regeneration.is_none() {
        return;
    }
    let library = app
        .song
        .as_ref()
        .map_or(app.builtin.as_ref(), |song| &song.libraries);
    let Some(state) = app.regeneration.as_mut() else {
        return;
    };
    let row = state.current();
    if state.form.cycle(row, delta, library) {
        state.clear_feedback();
    }
}

fn activate(app: &mut App) {
    let Some(row) = app.regeneration.as_ref().map(RegenerationState::current) else {
        return;
    };
    match row {
        Row::KeepSeed => {
            if let Some(state) = app.regeneration.as_mut()
                && state.form.toggle_keep_seed()
            {
                state.clear_feedback();
            }
        }
        Row::Use16 => {
            if let Some(state) = app.regeneration.as_mut() {
                state.form.toggle_use16();
                state.clear_feedback();
            }
        }
        Row::PreviewCandidate => actions::preview(app),
        Row::CommitRegeneration => actions::commit(app),
        Row::Close => close(app),
        row if row.is_freeze() => {
            if let Some(state) = app.regeneration.as_mut() {
                state.form.toggle_freeze(row);
                state.clear_feedback();
            }
        }
        _ => {}
    }
}

fn backspace_row(app: &mut App) {
    let Some(row) = app.regeneration.as_ref().map(RegenerationState::current) else {
        return;
    };
    if row == Row::Seed {
        if let Some(state) = app.regeneration.as_mut() {
            let before = state.form.seed_text.clone();
            state.form.backspace_seed();
            if state.form.seed_text != before {
                state.clear_feedback();
            }
        }
        return;
    }
    reset_or_clear(app, row);
}

fn delete_row(app: &mut App) {
    let Some(row) = app.regeneration.as_ref().map(RegenerationState::current) else {
        return;
    };
    if row == Row::Seed {
        if let Some(state) = app.regeneration.as_mut() {
            let before = state.form.seed_text.clone();
            state.form.clear_seed();
            if state.form.seed_text != before {
                state.clear_feedback();
            }
        }
        return;
    }
    reset_or_clear(app, row);
}

fn reset_or_clear(app: &mut App, row: Row) {
    let Some(state) = app.regeneration.as_mut() else {
        return;
    };
    if row.is_override() {
        state.form.reset_override(row);
        state.clear_feedback();
    } else if row.is_freeze() {
        state.form.clear_freeze(row);
        state.clear_feedback();
    }
}

/// Toggle the seed row between the target pattern's existing seed (origin
/// seed when present, otherwise the song generator seed) and blank. A missing
/// or stale target has no existing seed, so the toggle does nothing.
fn toggle_existing_seed(app: &mut App) {
    let Some(existing) = app.regeneration.as_ref().and_then(|state| {
        let song = app.song.as_ref()?;
        let pattern = state.target.pattern(song)?;
        Some(
            pattern
                .origin
                .as_ref()
                .map_or(song.generator.seed, |origin| origin.seed),
        )
    }) else {
        return;
    };
    if let Some(state) = app.regeneration.as_mut() {
        state.form.toggle_existing_seed(existing);
        state.clear_feedback();
    }
}

fn type_digit(app: &mut App, digit: u8) {
    let Some(row) = app.regeneration.as_ref().map(RegenerationState::current) else {
        return;
    };
    if row != Row::Seed {
        return;
    }
    let Some(state) = app.regeneration.as_mut() else {
        return;
    };
    state.clear_feedback();
    if let Err(error) = state.form.append_seed_digit(digit) {
        state.error = Some(error.to_string());
    }
}

/// Draw the overlay into the content area.
pub(crate) fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    render::draw(app, frame, area);
}
