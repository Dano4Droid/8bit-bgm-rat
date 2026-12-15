//! Pattern-level actions shared by the tracker and the generator overlay:
//! Regenerate (new or same seed) and Rebuild accompaniment.

use crate::generator::{Timing, next_seed, rebuild_accompaniment, regenerate_pattern};
use crate::model::chord::Chord;
use crate::model::ids::PatternId;
use crate::model::library::Library;
use crate::model::song::{GeneratorParams, Pattern};

use super::app::App;
use super::tracker;

/// The overlay's melody fields that override `origin.params` for a regeneration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MelodyOverrides {
    pub melo_density: u8,
    pub melo_use16: bool,
    pub melo_lowest_note: u8,
}

/// Regenerate `pattern_id` from its stored spans and origin settings.
pub(crate) fn regenerate(app: &mut App, pattern_id: PatternId, keep_seed: bool) {
    regenerate_with(app, pattern_id, keep_seed, None);
}

/// Regenerate with the overlay's melody fields layered over the stored settings.
pub(crate) fn regenerate_with(
    app: &mut App,
    pattern_id: PatternId,
    keep_seed: bool,
    overrides: Option<MelodyOverrides>,
) {
    let Some((pattern, mut params, library, chord, seed, defaults)) =
        prepared(app, pattern_id, keep_seed)
    else {
        return;
    };
    if let Some(overrides) = overrides {
        params.melo_density = overrides.melo_density;
        params.melo_use16 = overrides.melo_use16;
        params.melo_lowest_note = overrides.melo_lowest_note;
    }
    match regenerate_pattern(&pattern, &params, &library, &chord, seed, defaults) {
        Ok(mut fresh) => {
            fresh.id = pattern.id;
            fresh.name = pattern.name;
            replace(app, fresh);
        }
        Err(error) => app.set_status(error.to_string()),
    }
}

/// Keep the pattern's melody and re-roll its accompaniment.
pub(crate) fn rebuild(app: &mut App, pattern_id: PatternId) {
    let Some((pattern, params, library, chord, seed, defaults)) = prepared(app, pattern_id, false)
    else {
        return;
    };
    let seed = pattern
        .origin
        .as_ref()
        .map_or(seed, |origin| origin.seed.wrapping_add(1));
    match rebuild_accompaniment(&pattern, &params, &library, &chord, seed, defaults) {
        Ok(mut fresh) => {
            fresh.id = pattern.id;
            fresh.name = pattern.name;
            replace(app, fresh);
        }
        Err(error) => app.set_status(error.to_string()),
    }
}

type Prepared = (Pattern, GeneratorParams, Library, Chord, u64, Timing);

fn prepared(app: &mut App, pattern_id: PatternId, keep_seed: bool) -> Option<Prepared> {
    let song = app.song.as_ref()?;
    let pattern = song.pattern(pattern_id)?.clone();
    let params = pattern.origin.as_ref().map_or_else(
        || GeneratorParams::from(&song.generator),
        |origin| origin.params.clone(),
    );
    let Some(chord) = song.libraries.chord(song.generator.chord).cloned() else {
        app.set_status("the chord progression is missing");
        return None;
    };
    let seed = next_seed(&pattern, keep_seed, song.generator.seed);
    let defaults = Timing::from(&song.generator);
    Some((
        pattern,
        params,
        song.libraries.clone(),
        chord,
        seed,
        defaults,
    ))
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
        // The transport compiled the old steps; sounding them further would
        // play a pattern that no longer exists.
        app.stop_playback_if_pattern_regenerated(id);
    }
    app.markers.clear();
    app.mark_edited();
    if app.tracker.is_some() {
        tracker::refresh_lanes(app);
    }
}
