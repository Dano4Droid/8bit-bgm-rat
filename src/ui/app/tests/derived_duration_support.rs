//! Shared fixture and assertions for the derived duration cache tests.

use tempfile::TempDir;

use super::{app, app_with_position};
use crate::model::ids::PatternId;
use crate::model::step::Meter;
use crate::ui::App;
use crate::ui::operations::song_duration::{SongDurationFacts, format_transport, measure};
use crate::ui::operations::{ConfirmFlags, OperationOutput, OperationRequest, execute};
use crate::ui::test_support::{PositionHandle, full_song_compiles, reset_full_song_compiles};

pub(super) fn duration_app() -> (TempDir, App, PatternId) {
    let (directory, mut app, _log) = app();
    finish_duration_fixture(&mut app);
    let id = app.selected_pool().expect("one pattern");
    (directory, app, id)
}

pub(super) fn duration_app_with_position() -> (TempDir, App, PatternId, PositionHandle) {
    let (directory, mut app, _log, position) = app_with_position();
    finish_duration_fixture(&mut app);
    let id = app.selected_pool().expect("one pattern");
    (directory, app, id, position)
}

fn finish_duration_fixture(app: &mut App) {
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().expect("one pattern");
    let song = app.song.as_mut().expect("open song");
    song.generator.speed = 240;
    song.generator.step = 16;
    song.generator.meter = Meter { num: 4, den: 4 };
    song.arrangement = vec![id];
    song.playback.play_start = 0;
    song.playback.play_end = 0;
    song.playback.looping = true;
    app.mark_edited();
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    reset_full_song_compiles();
}

pub(super) fn duration_facts(app: &mut App) -> SongDurationFacts {
    let output = execute(app, OperationRequest::GetSongDuration).expect("duration read");
    let OperationOutput::SongDuration(facts) = output else {
        panic!("expected duration facts, got {output:?}");
    };
    facts
}

pub(super) fn discard_flags() -> ConfirmFlags {
    ConfirmFlags {
        discard: true,
        overwrite: false,
        confirm: false,
    }
}

/// Warm the cache, then assert the next read compiles exactly once, equals
/// the fresh pure measurement, and repeated status/read calls add no compile.
pub(super) fn assert_refreshed(app: &mut App) -> SongDurationFacts {
    reset_full_song_compiles();
    let cached = duration_facts(app);
    assert_eq!(
        full_song_compiles(),
        1,
        "one compile for the refreshed revision"
    );
    let fresh = measure(app.song().expect("open song")).expect("fresh measurement");
    assert_eq!(cached, fresh, "cached facts equal fresh calculation");
    reset_full_song_compiles();
    let status = app.status_text();
    assert_eq!(full_song_compiles(), 0, "status reuses the cache");
    assert!(
        status.contains(&format_transport(fresh.estimated_seconds)),
        "status shows the cached figure: {status}"
    );
    let output = execute(app, OperationRequest::GetSongDuration).expect("duration read");
    assert_eq!(full_song_compiles(), 0, "repeated read reuses the cache");
    assert_eq!(output, OperationOutput::SongDuration(fresh));
    cached
}

pub(super) fn assert_bump_refreshes(
    app: &mut App,
    edit: impl FnOnce(&mut App),
) -> SongDurationFacts {
    let revision = app.document_revision();
    edit(app);
    assert!(
        app.document_revision() > revision,
        "committed change bumps revision"
    );
    assert_refreshed(app)
}
