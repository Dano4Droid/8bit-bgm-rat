//! `apply_ops`: run an ordered list of document-mutation operations as one
//! atomic unit.
//!
//! Entries are parsed and class-checked by the API parser before this module
//! runs. Here they execute in order through the shared dispatch against an
//! isolated transaction app constructed by [`App::transaction`]: one copy of
//! the live song, the shared built-in library, mirrored read-only fields, and
//! inert view/playback state with a no-op audio stub that only mirrors whether
//! the live transport is playing (so `transpose_step_range`'s guard sees the
//! live transport). Inner snapshots, dirty marks and summaries stay on the
//! transaction. On success a final song differing from the still-untouched
//! live song commits as one snapshot and one dirty mark, followed by one
//! consolidated sync of every live side effect the transaction suppressed.
//! Any inner failure discards the transaction untouched.

use crate::model::song::Song;

use super::super::app::App;
use super::execute::execute_inner;
use super::outputs::OperationOutput;
use super::requests::OperationRequest;
use super::support::open_song;
use super::types::OperationError;

/// Execute a parsed batch. The open-song guard runs first: without a pre-batch
/// song there is nothing to clone, run against, or roll back to.
pub(crate) fn apply_ops(
    app: &mut App,
    ops: Vec<OperationRequest>,
) -> Result<OperationOutput, OperationError> {
    let song = open_song(app)?.clone();
    let mut transaction = App::transaction(app, song);
    let mut results = Vec::with_capacity(ops.len());
    for (index, request) in ops.into_iter().enumerate() {
        let name = request.name();
        match execute_inner(&mut transaction, request) {
            Ok(output) => results.push(output),
            Err(error) => return Err(error.for_batch_entry(index, name)),
        }
    }
    let changed = transaction
        .song
        .as_ref()
        .is_some_and(|song| app.song.as_ref().is_some_and(|live| song != live));
    if changed {
        commit(
            app,
            transaction.song.take().expect("transaction keeps its song"),
            &results,
        );
    }
    // Latest-generation warnings: inner results recorded on the
    // transaction's own recording point, so the live app replays them here
    // in entry order — the last warning-bearing inner result wins — whether
    // or not the batch changed the song.
    for output in &results {
        app.record_latest_generation(output);
    }
    Ok(OperationOutput::OperationsApplied { results })
}

/// Install the transaction's song as one undoable unit and replay its live
/// view/playback follow-ups.
fn commit(app: &mut App, song: Song, results: &[OperationOutput]) {
    // The live song is still byte-identical to the snapshot `push_undo` takes.
    app.push_undo();
    app.song = Some(song);
    app.mark_edited();
    let (libraries, looping) = {
        let song = app.song.as_ref().expect("the committed song is installed");
        (song.libraries.clone(), song.playback.looping)
    };
    app.audio.set_library(&libraries);
    app.audio.set_looped(looping);
    replay_follow_ups(app, results);
}

/// The batch-level replacement for every view/playback side effect the inner
/// operations performed on the transaction: per-output follow-ups in entry
/// order, then the batch-wide normalization.
fn replay_follow_ups(app: &mut App, results: &[OperationOutput]) {
    for output in results {
        app.apply_operation_follow_ups(output);
    }
    // A changed batch never leaves a transport playing over rewritten song
    // data, and its markers describe the pre-batch song.
    app.stop_playback_if_song_replaced();
    app.markers.clear();
    if app.tracker.is_some() {
        super::super::tracker::refresh_lanes(app);
    }
    repair_stale_selections(app);
    // Standalone generation resets the pool/arrangement cursors and both
    // Song-page scrolls; the transaction's copy of that effect is ours.
    if results
        .iter()
        .any(|output| matches!(output, OperationOutput::SongGenerated { .. }))
    {
        app.pool_selection = app
            .song
            .as_ref()
            .and_then(|song| song.patterns.first())
            .map(|pattern| pattern.id);
        app.arrangement_selection = 0;
        app.song_pool_scroll = 0;
        app.song_arrangement_scroll = 0;
    }
}

/// A dangling pool selection falls back to the first pattern and the
/// arrangement cursor clamps into the committed arrangement.
fn repair_stale_selections(app: &mut App) {
    let first = app
        .song
        .as_ref()
        .and_then(|song| song.patterns.first())
        .map(|pattern| pattern.id);
    let dangling = app.pool_selection.is_some_and(|id| {
        app.song
            .as_ref()
            .is_some_and(|song| song.pattern(id).is_none())
    });
    if dangling {
        app.pool_selection = first;
    }
    let len = app.song.as_ref().map_or(0, |song| song.arrangement.len());
    app.arrangement_selection = app.arrangement_selection.min(len.saturating_sub(1));
}
