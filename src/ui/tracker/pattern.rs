//! Tracker pattern actions: regenerate (new/same seed) and rebuild accompaniment.

use crate::generator::{Timing, next_seed, rebuild_accompaniment, regenerate_pattern};
use crate::model::song::{GeneratorParams, Pattern};

use super::super::app::App;
use super::refresh_lanes;

pub(crate) fn regenerate(app: &mut App, keep_seed: bool) {
    let Some((pattern, params, chord, seed, defaults)) = prepared(app, keep_seed) else {
        return;
    };
    match regenerate_pattern(&pattern, &params, &chord.1, &chord.0, seed, defaults) {
        Ok(mut fresh) => {
            fresh.id = pattern.id;
            fresh.name = pattern.name;
            replace(app, fresh);
        }
        Err(error) => app.set_status(error.to_string()),
    }
}

pub(crate) fn rebuild(app: &mut App) {
    let Some((pattern, params, chord, seed, defaults)) = prepared(app, false) else {
        return;
    };
    let seed = pattern
        .origin
        .as_ref()
        .map_or(seed, |origin| origin.seed.wrapping_add(1));
    match rebuild_accompaniment(&pattern, &params, &chord.1, &chord.0, seed, defaults) {
        Ok(mut fresh) => {
            fresh.id = pattern.id;
            fresh.name = pattern.name;
            replace(app, fresh);
        }
        Err(error) => app.set_status(error.to_string()),
    }
}

type Prepared = (
    Pattern,
    GeneratorParams,
    (crate::model::chord::Chord, crate::model::library::Library),
    u64,
    Timing,
);

fn prepared(app: &mut App, keep_seed: bool) -> Option<Prepared> {
    let tracker = app.tracker.as_ref()?;
    let song = app.song.as_ref()?;
    let pattern = song.pattern(tracker.pattern_id)?.clone();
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
        (chord, song.libraries.clone()),
        seed,
        defaults,
    ))
}

fn replace(app: &mut App, fresh: Pattern) {
    app.push_undo();
    let id = fresh.id;
    if let Some(slot) = app.song.as_mut().and_then(|song| {
        song.patterns
            .iter_mut()
            .find(|candidate| candidate.id == id)
    }) {
        *slot = fresh;
    }
    app.markers.clear();
    app.mark_edited();
    refresh_lanes(app);
}
