//! Generator operations: generate song, generate pattern, regenerate,
//! rebuild and the keep-notes transpose commit.
//!
//! Every operation feeds the pure generator the same inputs the
//! overlay handlers fed it — same params, library, chord, seed and
//! timing — so outcomes are identical whichever surface calls. Undo
//! and dirty rules mirror the handlers: one snapshot for generation,
//! regeneration and rebuild; the transpose commit is the carve-out
//! (dirty, no snapshot, refused atomically out of range).

use crate::generator::{
    Timing, generate_pattern, generate_song, next_seed, rebuild_accompaniment, regenerate_pattern,
};
use crate::model::ids::PatternId;
use crate::model::note::{LaneNote, NOTE_MAX, NOTE_MIN};
use crate::model::song::{GeneratorParams, PATTERN_STEPS, Pattern, SongGenerator};
use crate::model::step::{Lane, Step};

use super::super::app::App;
use super::generator_validation::{validate_params, validate_timing_values};
use super::outputs::OperationOutput;
use super::support::validation_failed;
use super::support::{distinct_arrangement_ids, open_song, open_song_mut, pattern};
use super::types::{
    ConfirmFlags, ConfirmationKind, OperationError, RegenOverrides, require_confirmation,
};

/// One melody warning for a degenerate lane, or `None` when it is healthy:
/// no pitched melody note is empty, every onset at one pitch is
/// single-pitch, and 2-3 onsets over at least two pitches are sparse.
/// Holds and rests are not onsets.
fn melody_warning(pattern: &Pattern) -> Option<String> {
    let mut onsets = 0_usize;
    let mut first_pitch: Option<u8> = None;
    let mut varied = false;
    for step in &pattern.steps {
        if let LaneNote::Pitch(pitch) = step.melody.note {
            onsets += 1;
            match first_pitch {
                None => first_pitch = Some(pitch),
                Some(first) if first != pitch => varied = true,
                _ => {}
            }
        }
    }
    let label = format!("pattern {} ({})", pattern.id, pattern.name);
    if onsets == 0 {
        Some(format!("{label}: melody lane empty"))
    } else if !varied {
        Some(format!("{label}: single-pitch melody"))
    } else if onsets <= 3 {
        Some(format!("{label}: sparse melody ({onsets} onsets)"))
    } else {
        None
    }
}

/// Melody warnings for `patterns`: at most one per pattern, in order.
pub(crate) fn melody_warnings(patterns: &[Pattern]) -> Vec<String> {
    patterns.iter().filter_map(melody_warning).collect()
}

/// Generate the whole song and commit `generator` as the song defaults.
pub(crate) fn generate_song_op(
    app: &mut App,
    generator: SongGenerator,
    flags: &ConfirmFlags,
) -> Result<OperationOutput, OperationError> {
    let song = open_song(app)?;
    validate_params(&GeneratorParams::from(&generator), &song.libraries)?;
    if !song.patterns.is_empty() {
        require_confirmation(
            ConfirmationKind::Confirm,
            flags,
            "generate song replaces the pattern pool and arrangement",
        )?;
    }
    let library = song.libraries.clone();
    let generated = generate_song(&generator, &library)
        .map_err(|error| validation_failed(error.to_string()))?;
    let patterns = generated.patterns.len();
    let warnings = melody_warnings(&generated.patterns);
    let bars = generator.bars;
    app.push_undo();
    open_song_mut(app)?.generator = generator;
    app.apply_generated_song(
        generated.patterns,
        generated.arrangement,
        generated.timing.speed,
    );
    Ok(OperationOutput::SongGenerated {
        patterns,
        bars,
        warnings,
    })
}

/// Generate one bar into a new pool pattern and reference it.
pub(crate) fn generate_pattern_op(
    app: &mut App,
    seed: u64,
    pattern_chord: crate::model::ids::ChordId,
    pattern_entry: usize,
    params: GeneratorParams,
    timing: Timing,
    pool_index: Option<usize>,
    arrangement_slot: Option<usize>,
) -> Result<OperationOutput, OperationError> {
    let song = open_song(app)?;
    validate_params(&params, &song.libraries)?;
    validate_timing_values(timing.speed, timing.meter, timing.step)?;
    let Some(progression) = song.libraries.chord(pattern_chord).cloned() else {
        return Err(validation_failed(
            "the pattern chord progression is missing",
        ));
    };
    let library = song.libraries.clone();
    let defaults = Timing::from(&song.generator);
    let name = format!("Pattern {}", song.patterns.len() + 1);
    let mut pattern = generate_pattern(
        &progression,
        pattern_entry,
        &params,
        &library,
        params.layout,
        seed,
        timing,
        defaults,
        &name,
    )
    .map_err(|error| validation_failed(error.to_string()))?;
    app.push_undo();
    let (id, pool_index, slot, old_len) = {
        let song = open_song_mut(app)?;
        let id = song
            .patterns
            .iter()
            .map(|candidate| candidate.id)
            .max()
            .unwrap_or(0)
            + 1;
        pattern.id = id;
        let pool_index = pool_index
            .unwrap_or(song.patterns.len())
            .min(song.patterns.len());
        song.patterns.insert(pool_index, pattern);
        let old_len = song.arrangement.len();
        let slot = arrangement_slot.unwrap_or(old_len).min(old_len);
        song.arrangement.insert(slot, id);
        if old_len == 0 {
            song.playback.play_start = 0;
            song.playback.play_end = 0;
        }
        (id, pool_index, slot, old_len)
    };
    if old_len > 0 {
        app.extend_play_range_for_insert(slot, old_len);
    }
    app.clamp_play_range();
    app.markers.clear();
    app.mark_edited();
    app.stop_playback_if_pattern_regenerated(id);
    Ok(OperationOutput::PatternGenerated {
        pattern_id: id,
        name,
        pool_index,
        arrangement_slot: slot,
    })
}

struct Prepared {
    pattern: Pattern,
    params: GeneratorParams,
    library: crate::model::library::Library,
    chord: crate::model::chord::Chord,
    seed: u64,
    defaults: Timing,
}

fn prepared(app: &App, pattern_id: PatternId, keep_seed: bool) -> Result<Prepared, OperationError> {
    let song = open_song(app)?;
    let pattern = pattern(song, pattern_id)?.clone();
    let params = pattern.origin.as_ref().map_or_else(
        || GeneratorParams::from(&song.generator),
        |origin| origin.params.clone(),
    );
    let Some(chord) = song.libraries.chord(song.generator.chord).cloned() else {
        return Err(validation_failed("the chord progression is missing"));
    };
    let seed = next_seed(&pattern, keep_seed, song.generator.seed);
    Ok(Prepared {
        pattern,
        params,
        library: song.libraries.clone(),
        chord,
        seed,
        defaults: Timing::from(&song.generator),
    })
}

fn replace(app: &mut App, fresh: Pattern) {
    app.push_undo();
    let id = fresh.id;
    let replaced = if let Some(slot) = app.song.as_mut().and_then(|song| {
        song.patterns
            .iter_mut()
            .find(|candidate| candidate.id == id)
    }) {
        *slot = fresh;
        true
    } else {
        false
    };
    if replaced {
        app.stop_playback_if_pattern_regenerated(id);
    }
    app.markers.clear();
    app.mark_edited();
    if app.tracker.is_some() {
        super::super::tracker::refresh_lanes(app);
    }
}

/// Regenerate `pattern_id` from its stored spans and origin settings.
pub(crate) fn regenerate_pattern_op(
    app: &mut App,
    pattern_id: PatternId,
    keep_seed: bool,
    overrides: Option<RegenOverrides>,
) -> Result<OperationOutput, OperationError> {
    let prepared = prepared(app, pattern_id, keep_seed)?;
    let mut params = prepared.params;
    if let Some(overrides) = overrides {
        params.melo_density = overrides.melo_density;
        params.melo_use16 = overrides.melo_use16;
        params.melo_lowest_note = overrides.melo_lowest_note;
    }
    validate_params(&params, &prepared.library)?;
    let mut fresh = regenerate_pattern(
        &prepared.pattern,
        &params,
        &prepared.library,
        &prepared.chord,
        prepared.seed,
        prepared.defaults,
    )
    .map_err(|error| validation_failed(error.to_string()))?;
    fresh.id = prepared.pattern.id;
    fresh.name = prepared.pattern.name.clone();
    let name = fresh.name.clone();
    let warnings = melody_warnings(std::slice::from_ref(&fresh));
    replace(app, fresh);
    Ok(OperationOutput::PatternRegenerated {
        pattern_id,
        name,
        keep_seed,
        warnings,
    })
}

/// Keep the pattern's melody and re-roll its accompaniment.
pub(crate) fn rebuild_pattern_op(
    app: &mut App,
    pattern_id: PatternId,
) -> Result<OperationOutput, OperationError> {
    let prepared = prepared(app, pattern_id, false)?;
    validate_params(&prepared.params, &prepared.library)?;
    let seed = prepared
        .pattern
        .origin
        .as_ref()
        .map_or(prepared.seed, |origin| origin.seed.wrapping_add(1));
    let mut fresh = rebuild_accompaniment(
        &prepared.pattern,
        &prepared.params,
        &prepared.library,
        &prepared.chord,
        seed,
        prepared.defaults,
    )
    .map_err(|error| validation_failed(error.to_string()))?;
    fresh.id = prepared.pattern.id;
    fresh.name = prepared.pattern.name.clone();
    let name = fresh.name.clone();
    replace(app, fresh);
    Ok(OperationOutput::PatternRebuilt { pattern_id, name })
}

/// Shift every pitched lane note by `delta`; `None` when a pitch would
/// leave `0..59` or the pattern is not one bar of 16 steps.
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

/// Commit a transpose, shifting the target's pitches in place when
/// `keep_notes`. Carve-out: dirty, no undo snapshot.
pub(crate) fn commit_transpose(
    app: &mut App,
    transpose: i8,
    keep_notes: bool,
    pattern_id: Option<PatternId>,
) -> Result<OperationOutput, OperationError> {
    if !(-5..=6).contains(&transpose) {
        return Err(validation_failed("transpose must be in -5..=6"));
    }
    let song = open_song(app)?;
    let previous = song.generator.transpose;
    if transpose == previous || !keep_notes {
        return Ok(OperationOutput::TransposeCommitted {
            transpose,
            pattern_id,
            shifted_patterns: 0,
            changed: false,
        });
    }
    let ids = match pattern_id {
        Some(id) => {
            pattern(song, id)?;
            vec![id]
        }
        None => distinct_arrangement_ids(app),
    };
    if ids.is_empty() {
        open_song_mut(app)?.generator.transpose = transpose;
        app.mark_edited();
        return Ok(OperationOutput::TransposeCommitted {
            transpose,
            pattern_id,
            shifted_patterns: 0,
            changed: true,
        });
    }
    let delta = transpose.wrapping_sub(previous);
    let shifted: Option<Vec<(PatternId, Vec<Step>)>> = ids
        .iter()
        .map(|id| {
            let pattern = song.pattern(*id)?;
            Some((*id, shift_steps(&pattern.steps, delta)?))
        })
        .collect();
    let Some(shifted) = shifted else {
        return Err(validation_failed(
            "transpose would move a note outside 0..59",
        ));
    };
    let shifted_patterns = shifted.len();
    {
        let song = open_song_mut(app)?;
        for (id, steps) in shifted {
            if let Some(pattern) = song.patterns.iter_mut().find(|pattern| pattern.id == id) {
                pattern.steps = steps;
                if let Some(origin) = pattern.origin.as_mut() {
                    origin.params.transpose = transpose;
                }
            }
        }
        song.generator.transpose = transpose;
    }
    app.markers.clear();
    app.mark_edited();
    Ok(OperationOutput::TransposeCommitted {
        transpose,
        pattern_id,
        shifted_patterns,
        changed: true,
    })
}
