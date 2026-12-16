//! Generate song, Generate pattern, Rebuild and the keep-notes
//! transpose commit. Every action delegates to the shared operation
//! layer; the overlay keeps only its dialog, status and error text.

use crate::generator::GeneratorError;

use super::super::app::App;
use super::super::dialog::{ConfirmAction, Dialog};
use super::super::operations::{ConfirmFlags, OperationRequest, execute};
use super::super::pattern_actions::{self, MelodyOverrides};
use super::form::GeneratorTarget;
use super::{close, set_error};

/// Run the Generate song action, confirming first when it would replace a non-empty pool.
pub(crate) fn request_generate_song(app: &mut App) {
    if form(app).is_none() {
        return;
    }
    if form(app).is_some_and(|form| form.bars == 0) {
        set_error(app, GeneratorError::Bars(0).to_string());
        return;
    }
    let pool_empty = app
        .song
        .as_ref()
        .is_none_or(|song| song.patterns.is_empty());
    if pool_empty {
        run_generate_song(app);
        return;
    }
    app.dialog = Some(Dialog::confirm(
        "Generate song replaces the pattern pool and arrangement. Continue?",
        &["Generate", "Cancel"],
        ConfirmAction::GenerateSong,
    ));
}

/// Generate the whole song from the overlay form and commit it as the song defaults.
pub(crate) fn run_generate_song(app: &mut App) {
    let Some(form) = form(app).cloned() else {
        return;
    };
    // The confirm dialog (or the empty-pool fast path above) has
    // already proved the flag this call carries.
    let flags = if app
        .song
        .as_ref()
        .is_some_and(|song| !song.patterns.is_empty())
    {
        ConfirmFlags::confirmed()
    } else {
        ConfirmFlags::none()
    };
    match execute(
        app,
        OperationRequest::GenerateSong {
            generator: form.to_generator(),
            flags,
        },
    ) {
        Ok(_) => {
            close(app);
            app.set_status("Generated song");
        }
        Err(error) => set_error(app, error.message()),
    }
}

/// Generate one bar into a new pool pattern and add a reference to it.
pub(crate) fn generate_new_pattern(app: &mut App) {
    let Some(form) = form(app).cloned() else {
        return;
    };
    let Some(song) = app.song.as_ref() else {
        return;
    };
    let target_index = app
        .selected_pool()
        .and_then(|id| song.patterns.iter().position(|pattern| pattern.id == id))
        .map(|index| index + 1)
        .unwrap_or(song.patterns.len());
    let slot = app.arrangement_selection;
    match execute(
        app,
        OperationRequest::GeneratePattern {
            seed: form.seed,
            pattern_chord: form.pattern_chord,
            pattern_entry: form.pattern_entry,
            params: form.params(),
            timing: form.timing(),
            pool_index: Some(target_index),
            arrangement_slot: Some(slot),
        },
    ) {
        Ok(_) => {
            close(app);
            app.set_status("Generated pattern");
        }
        Err(error) => set_error(app, error.message()),
    }
}

/// Run the Rebuild accompaniment action against the selected pool pattern.
pub(crate) fn rebuild(app: &mut App) {
    let Some(id) = app.selected_pool() else {
        set_error(app, "select a pool pattern to rebuild");
        return;
    };
    pattern_actions::rebuild(app, id);
}

/// Regenerate the selected pool pattern with the form's melody fields applied.
pub(crate) fn regenerate(app: &mut App, keep_seed: bool) {
    let Some(id) = app.selected_pool() else {
        set_error(app, "select a pool pattern to regenerate");
        return;
    };
    let overrides = form(app).map(|form| MelodyOverrides {
        melo_density: form.melo_density,
        melo_use16: form.melo_use16,
        melo_lowest_note: form.melo_lowest_note,
    });
    pattern_actions::regenerate_with(app, id, keep_seed, overrides);
}

/// Commit the form's transpose. With keep notes it shifts the target's pitches in place.
pub(crate) fn commit_transpose(app: &mut App, previous: i8) -> bool {
    let Some(form) = form(app).cloned() else {
        return true;
    };
    if form.transpose == previous || !form.keep_notes {
        return true;
    }
    if app.song.is_none() {
        return true;
    }
    let song_target = app
        .generator
        .as_ref()
        .is_none_or(|state| state.target == GeneratorTarget::Song);
    let pattern_id = if song_target {
        None
    } else {
        app.selected_pool()
    };
    if !song_target && pattern_id.is_none() {
        set_error(app, "select a pool pattern to transpose");
        if let Some(state) = app.generator.as_mut() {
            state.form.transpose = previous;
        }
        return false;
    }
    match execute(
        app,
        OperationRequest::CommitTranspose {
            transpose: form.transpose,
            keep_notes: form.keep_notes,
            pattern_id,
        },
    ) {
        Ok(_) => {
            app.set_status("Transposed");
            true
        }
        Err(error) => {
            set_error(app, error.message());
            if let Some(state) = app.generator.as_mut() {
                state.form.transpose = previous;
            }
            false
        }
    }
}

/// The open overlay's form, if any.
pub(crate) fn form(app: &App) -> Option<&super::form::GeneratorForm> {
    app.generator.as_ref().map(|state| &state.form)
}

pub(crate) fn distinct_arrangement_ids(app: &App) -> Vec<crate::model::ids::PatternId> {
    let Some(song) = app.song.as_ref() else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for id in &song.arrangement {
        if !ids.contains(id) {
            ids.push(*id);
        }
    }
    ids
}
