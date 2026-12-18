//! Shared fixture and assertions for the cached Song rows tests: a song with
//! duplicate and unknown arrangement references, provenance cells, a layout
//! override, warning markers, and map-backed lookups.

use tempfile::TempDir;

use super::derived_analysis_support::draw_song_page;
use super::{app, app_with_position, generated};
use crate::model::ids::PatternId;
use crate::model::layout::Layout;
use crate::model::note::LaneNote;
use crate::ui::App;
use crate::ui::operations::{OperationRequest, execute};
use crate::ui::song::{self, SongRows};
use crate::ui::test_support::{PositionHandle, full_song_compiles, reset_full_song_compiles};

/// A song whose rows exercise every derived cell: generated provenance,
/// an unknown origin progression, a hand-made pattern, a layout override, a
/// warned melody, duplicate slot references, and an unknown slot reference.
pub(super) fn rows_app() -> (TempDir, App) {
    let (directory, mut app, _log) = app();
    finish_rows_fixture(&mut app);
    (directory, app)
}

pub(super) fn rows_app_with_position() -> (TempDir, App, PositionHandle) {
    let (directory, mut app, _log, position) = app_with_position();
    finish_rows_fixture(&mut app);
    (directory, app, position)
}

fn finish_rows_fixture(app: &mut App) {
    generated(app);
    app.new_empty_pattern();
    let hand_made = app.selected_pool().expect("new hand-made pattern");
    let warned = app.song.as_ref().expect("song").patterns[1].id;
    let dashed = app.song.as_ref().expect("song").patterns[2].id;
    execute(
        app,
        OperationRequest::SetPatternLayout {
            pattern_id: warned,
            layout: Some(Layout::DRUMS),
        },
    )
    .expect("layout override");
    {
        let song = app.song.as_mut().expect("open song");
        let pattern = song
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == warned)
            .expect("warned pattern");
        for step in &mut pattern.steps {
            step.melody.note = LaneNote::Pitch(36);
        }
        song.patterns
            .iter_mut()
            .find(|pattern| pattern.id == dashed)
            .expect("dashed pattern")
            .origin
            .as_mut()
            .expect("generated origin")
            .params
            .chord = 999;
        song.arrangement.push(hand_made);
        song.arrangement.push(999_999);
    }
    app.mark_edited();
    app.dirty = false;
    app.undo.clear();
    app.redo.clear();
    reset_full_song_compiles();
}

pub(super) fn warned_pattern(app: &App) -> PatternId {
    app.song.as_ref().expect("song").patterns[1].id
}

pub(super) fn dashed_pattern(app: &App) -> PatternId {
    app.song.as_ref().expect("song").patterns[2].id
}

pub(super) fn hand_made_pattern(app: &App) -> PatternId {
    app.song
        .as_ref()
        .expect("song")
        .patterns
        .last()
        .expect("hand-made pattern")
        .id
}

/// Compare the cached rows with a fresh derivation of the open song.
pub(super) fn assert_cached_matches_fresh(app: &App) -> SongRows {
    let song = app.song().expect("open song");
    let cached = app.cached_song_rows(song);
    let fresh = song::fresh_rows(song);
    assert_eq!(
        cached.as_ref(),
        &fresh,
        "cached Song rows equal the fresh derivation"
    );
    cached.as_ref().clone()
}

/// Draw the Song page at the current revision, assert rows add no compile and
/// match fresh, and assert a repeated draw is identical and still compile-free.
pub(super) fn assert_rows_refreshed(app: &mut App) -> SongRows {
    reset_full_song_compiles();
    let page = draw_song_page(app, 120, 40);
    assert_eq!(
        full_song_compiles(),
        0,
        "Song rows and markers add no compile"
    );
    let rows = assert_cached_matches_fresh(app);
    reset_full_song_compiles();
    let again = draw_song_page(app, 120, 40);
    assert_eq!(
        full_song_compiles(),
        0,
        "repeated Song draw adds no compile"
    );
    assert_eq!(page, again, "repeated Song draw is identical");
    rows
}

/// Assert a committed edit bumps the revision and refreshes the rows on the
/// next Song-page draw.
pub(super) fn assert_bump_rows_refreshes(app: &mut App, edit: impl FnOnce(&mut App)) -> SongRows {
    let revision = app.document_revision();
    edit(app);
    assert!(
        app.document_revision() > revision,
        "committed change bumps revision"
    );
    assert_rows_refreshed(app)
}
