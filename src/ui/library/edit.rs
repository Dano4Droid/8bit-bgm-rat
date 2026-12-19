//! Shared Library editing helpers: snapshots, ids, names, audition and item access.

use ratatui::crossterm::event::KeyEvent;

use crate::model::library::Library;
use crate::model::tone::Wave;

use super::super::app::App;
use super::super::operations::library_edit_ops::update_instrument_session;
use super::super::operations::library_ops::rename_library_item_session;
use super::super::operations::{InstrumentFields, LibraryKind};
use super::super::widgets::{TextField, TextFieldOutcome};
use super::LibraryState;
use super::chords;
use super::rows::Page;

/// Push one snapshot for a structural edit (Add, Copy, Delete, reorder, Reset, grid write).
pub(super) fn snapshot(app: &mut App) {
    app.push_undo();
}

/// Push one snapshot per editing session on the selected item.
pub(super) fn begin_edit(app: &mut App, state: &mut LibraryState) {
    if !state.snapshot_taken {
        app.push_undo();
        state.snapshot_taken = true;
    }
}

/// Mark the song edited and clear the inline error.
pub(super) fn touched(app: &mut App, state: &mut LibraryState) {
    app.mark_edited();
    state.error = None;
}

/// The selected item index, clamped into the page's list.
pub(super) fn selected_index(state: &LibraryState, library: &Library) -> Option<usize> {
    let len = state.page.len(library);
    (len > 0).then(|| state.item.min(len - 1))
}

/// A pitch as a note name.
pub(super) use crate::model::note::note_name;

/// The tone id audition falls back to: id 0 when present, else the first tone.
pub(super) fn fallback_tone(library: &Library) -> Option<u32> {
    if library.tone(0).is_some() {
        Some(0)
    } else {
        library.tones.first().map(|tone| tone.id)
    }
}

/// The single audition note rule: the last strip click on this screen, else the song's
/// `melo_lowest_note` (28 with no song). Never the cursor lane's note.
pub(super) fn audition_note(app: &App) -> u8 {
    app.last_strip_note.unwrap_or_else(|| {
        app.song
            .as_ref()
            .map_or(28, |song| song.generator.melo_lowest_note)
    })
}

/// Audition a library tone through the audio seam.
pub(super) fn audition_tone(app: &mut App, tone: u32) {
    if app.library().tone(tone).is_none() {
        return;
    }
    let note = audition_note(app);
    app.audio.preview_note(note, tone);
}

/// Audition a library instrument through the audio seam, with the fallback tone.
pub(super) fn audition_instrument(app: &mut App, instrument: u32) {
    let library = app.library();
    if library.instrument(instrument).is_none() {
        return;
    }
    let Some(tone) = fallback_tone(library) else {
        return;
    };
    let note = audition_note(app);
    app.audio.preview_instrument(note, instrument, tone);
}

/// The wave cycle order.
pub(super) const WAVES: [Wave; 4] = [Wave::Pulse, Wave::Square, Wave::Triangle, Wave::Noise];

/// Cycle a wave by `delta`.
pub(super) fn cycle_wave(wave: Wave, delta: i32) -> Wave {
    let index = WAVES
        .iter()
        .position(|candidate| *candidate == wave)
        .unwrap_or(0);
    WAVES[(index as i32 + delta).rem_euclid(WAVES.len() as i32) as usize]
}

/// Apply one name-editor key to the focused row. `true` when the key was consumed.
pub(super) fn name_row_key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    sync_name_field(app, state);
    let Some(field) = state.name_field.as_mut() else {
        return false;
    };
    let (outcome, value) = {
        let outcome = field.handle_key(key);
        (outcome, field.value())
    };
    apply_name_outcome(app, state, outcome, value)
}

/// Insert pasted text into the focused name row with the field's charset and cap.
pub(super) fn name_row_paste(app: &mut App, state: &mut LibraryState, text: &str) {
    sync_name_field(app, state);
    let Some(field) = state.name_field.as_mut() else {
        return;
    };
    let (outcome, value) = {
        let outcome = field.insert_str(text);
        (outcome, field.value())
    };
    apply_name_outcome(app, state, outcome, value);
}

fn apply_name_outcome(
    app: &mut App,
    state: &mut LibraryState,
    outcome: TextFieldOutcome,
    value: String,
) -> bool {
    match outcome {
        TextFieldOutcome::Edited => {
            // Cursor moves arrive as `Edited` too; only a changed value is an edit,
            // otherwise merely focusing the row would dirty the song and push undo.
            let current = item_name(app, state);
            if value != current {
                if chords::refuse_page_edit(app, state) {
                    // Refused: keep the editor showing the stored name.
                    state.name_field = Some(TextField::name(&current));
                } else {
                    begin_edit(app, state);
                    set_item_name(app, state, &value);
                }
            }
            true
        }
        TextFieldOutcome::Commit => {
            state.name_field = None;
            true
        }
        TextFieldOutcome::Cancel => {
            let original = state.name_original.clone();
            if original != item_name(app, state) && !chords::refuse_page_edit(app, state) {
                begin_edit(app, state);
                set_item_name(app, state, &original);
            }
            state.name_field = None;
            true
        }
        TextFieldOutcome::Ignored => false,
    }
}

/// Ensure the shared name editor exists while a name row is focused.
pub(super) fn sync_name_field(app: &App, state: &mut LibraryState) {
    if !state.page.is_name_row(state.row) {
        state.name_field = None;
        return;
    }
    if state.name_field.is_some() {
        return;
    }
    let value = item_name(app, state);
    state.name_original = value.clone();
    state.name_field = Some(TextField::name(&value));
}

/// Drop the shared editor when the row or item changes.
pub(super) fn leave_name_row(state: &mut LibraryState) {
    state.name_field = None;
}

/// The selected item's name.
pub(super) fn item_name(app: &App, state: &LibraryState) -> String {
    let library = app.library();
    let Some(index) = selected_index(state, library) else {
        return String::new();
    };
    match state.page {
        Page::Presets => library.presets.get(index).map(|item| item.name.clone()),
        Page::Chords => library.chords.get(index).map(|item| item.name.clone()),
        Page::Bass => library.bass.get(index).map(|item| item.name.clone()),
        Page::Drums => library.drums.get(index).map(|item| item.name.clone()),
        Page::Rhythms => library.rhythms.get(index).map(|item| item.name.clone()),
        Page::Tones => library.tones.get(index).map(|item| item.name.clone()),
        Page::Instruments if state.row == 1 => {
            library.instruments.get(index).map(|item| item.abbr.clone())
        }
        Page::Instruments => library.instruments.get(index).map(|item| item.name.clone()),
    }
    .unwrap_or_default()
}

/// Write the selected item's name through the operation layer's
/// session apply (the caller owns the session snapshot). The
/// Instruments abbreviation row writes `abbr` instead of the name.
pub(super) fn set_item_name(app: &mut App, state: &LibraryState, value: &str) {
    let library = app.library();
    let Some(index) = selected_index(state, library) else {
        return;
    };
    let Some(id) = state.page.ids(library).get(index).copied() else {
        return;
    };
    if state.page == Page::Instruments && state.row == 1 {
        let _ = update_instrument_session(
            app,
            id,
            InstrumentFields {
                abbr: Some(value.to_owned()),
                ..InstrumentFields::default()
            },
        );
        return;
    }
    let _ = rename_library_item_session(app, LibraryKind::from_page(state.page), id, value);
}

/// Accumulate one digit into a clamped numeric value.
pub(super) fn accumulate(current: u32, digit: u8, max: u32) -> u32 {
    current
        .saturating_mul(10)
        .saturating_add(u32::from(digit))
        .min(max)
}
