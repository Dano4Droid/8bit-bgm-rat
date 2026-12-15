//! Generate song, Generate pattern, Rebuild and the keep-notes transpose commit.

use crate::generator::{GeneratorError, Timing, generate_pattern, generate_song};
use crate::model::ids::PatternId;
use crate::model::note::{NOTE_MAX, NOTE_MIN};
use crate::model::song::{PATTERN_STEPS, Pattern};
use crate::model::step::{Lane, Step};

use super::super::app::App;
use super::super::dialog::{ConfirmAction, Dialog};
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
    let Some(library) = app.song.as_ref().map(|song| song.libraries.clone()) else {
        return;
    };
    let generator = form.to_generator();
    match generate_song(&generator, &library) {
        Ok(generated) => {
            app.push_undo();
            if let Some(song) = app.song.as_mut() {
                song.generator = generator;
            }
            app.apply_generated_song(
                generated.patterns,
                generated.arrangement,
                generated.timing.speed,
            );
            close(app);
            app.set_status("Generated song");
        }
        Err(error) => set_error(app, error.to_string()),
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
    let Some(progression) = song.libraries.chord(form.pattern_chord).cloned() else {
        set_error(app, "the pattern chord progression is missing");
        return;
    };
    let library = song.libraries.clone();
    let defaults = Timing::from(&song.generator);
    let name = format!("Pattern {}", song.patterns.len() + 1);
    let target_index = app
        .selected_pool()
        .and_then(|id| song.patterns.iter().position(|pattern| pattern.id == id))
        .map(|index| index + 1)
        .unwrap_or(song.patterns.len());

    match generate_pattern(
        &progression,
        form.pattern_entry,
        &form.params(),
        &library,
        form.layout,
        form.seed,
        form.timing(),
        defaults,
        &name,
    ) {
        Ok(pattern) => insert_pattern(app, pattern, target_index),
        Err(error) => set_error(app, error.to_string()),
    }
}

fn insert_pattern(app: &mut App, pattern: Pattern, index: usize) {
    app.push_undo();
    let Some(song) = app.song.as_mut() else {
        return;
    };
    let id = song
        .patterns
        .iter()
        .map(|candidate| candidate.id)
        .max()
        .unwrap_or(0)
        + 1;
    let mut pattern = pattern;
    pattern.id = id;
    let index = index.min(song.patterns.len());
    song.patterns.insert(index, pattern);
    let old_len = song.arrangement.len();
    let slot = app.arrangement_selection.min(old_len);
    song.arrangement.insert(slot, id);
    if old_len == 0 {
        song.playback.play_start = 0;
        song.playback.play_end = 0;
    }
    if old_len > 0 {
        app.extend_play_range_for_insert(slot, old_len);
    }
    app.pool_selection = Some(id);
    app.clamp_play_range();
    app.markers.clear();
    app.mark_edited();
    // The new slot changes the arrangement a running song transport
    // compiled; a tracker loop of another pattern is unaffected.
    app.stop_playback_if_pattern_regenerated(id);
    close(app);
    app.set_status("Generated pattern");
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
    if form.transpose == previous {
        return true;
    }
    if !form.keep_notes {
        return true;
    }
    let Some(song) = app.song.as_ref() else {
        return true;
    };
    let song_target = app
        .generator
        .as_ref()
        .is_none_or(|state| state.target == GeneratorTarget::Song);
    let ids = match song_target {
        true => distinct_arrangement_ids(app),
        false => app.selected_pool().into_iter().collect(),
    };
    if ids.is_empty() {
        if song_target {
            // No notes to shift yet: the value still becomes the song's transpose.
            if let Some(song) = app.song.as_mut() {
                song.generator.transpose = form.transpose;
            }
            app.mark_edited();
            app.set_status("Transposed");
            return true;
        }
        set_error(app, "select a pool pattern to transpose");
        if let Some(state) = app.generator.as_mut() {
            state.form.transpose = previous;
        }
        return false;
    }
    let delta = form.transpose - previous;
    let shifted: Option<Vec<(PatternId, Vec<Step>)>> = ids
        .iter()
        .map(|id| {
            let pattern = song.pattern(*id)?;
            Some((*id, shift_steps(&pattern.steps, delta)?))
        })
        .collect();
    let Some(shifted) = shifted else {
        set_error(app, "transpose would move a note outside 0..59");
        if let Some(state) = app.generator.as_mut() {
            state.form.transpose = previous;
        }
        return false;
    };
    let Some(song) = app.song.as_mut() else {
        return true;
    };
    for (id, steps) in shifted {
        if let Some(pattern) = song.patterns.iter_mut().find(|pattern| pattern.id == id) {
            pattern.steps = steps;
            if let Some(origin) = pattern.origin.as_mut() {
                origin.params.transpose = form.transpose;
            }
        }
    }
    song.generator.transpose = form.transpose;
    app.markers.clear();
    app.mark_edited();
    app.set_status("Transposed");
    true
}

pub(super) fn distinct_arrangement_ids(app: &App) -> Vec<PatternId> {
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

/// Shift every pitched lane note by `delta`; `None` when a pitch would leave `0..59`.
fn shift_steps(steps: &[Step], delta: i8) -> Option<Vec<Step>> {
    let mut shifted = steps.to_vec();
    if shifted.len() != PATTERN_STEPS {
        return None;
    }
    for step in &mut shifted {
        for lane in Lane::ALL {
            let cell = step.lane_mut(lane);
            if let crate::model::note::LaneNote::Pitch(pitch) = cell.note {
                let target = i32::from(pitch) + i32::from(delta);
                if !(i32::from(NOTE_MIN)..=i32::from(NOTE_MAX)).contains(&target) {
                    return None;
                }
                cell.note = crate::model::note::LaneNote::Pitch(target as u8);
            }
        }
    }
    Some(shifted)
}

/// The open overlay's form, if any.
pub(crate) fn form(app: &App) -> Option<&super::form::GeneratorForm> {
    app.generator.as_ref().map(|state| &state.form)
}
