//! Shared fixtures for the `apply_ops` operation-seam tests.

use tempfile::TempDir;

use super::super::{OperationError, OperationOutput, OperationRequest, execute};
use crate::model::ids::PatternId;
use crate::model::song::Song;
use crate::ui::App;
use crate::ui::test_support::{CallLog, PositionHandle, RecordingAudio};

pub(super) struct BatchApp {
    pub(super) _directory: TempDir,
    pub(super) app: App,
    pub(super) id: PatternId,
    pub(super) log: CallLog,
    pub(super) position: PositionHandle,
}

pub(super) fn batch_app() -> BatchApp {
    let directory = tempfile::tempdir().expect("temp dir");
    let (audio, log) = RecordingAudio::new();
    let position = audio.position_handle();
    let mut app = App::new(Box::new(audio), directory.path());
    app.new_empty_pattern();
    let id = app
        .song
        .as_ref()
        .and_then(|song| song.patterns.first())
        .expect("one pattern")
        .id;
    clean_baseline(&mut app);
    BatchApp {
        _directory: directory,
        app,
        id,
        log,
        position,
    }
}

pub(super) fn clean_baseline(app: &mut App) {
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    app.export_summary = None;
    app.pool_selection = None;
    app.arrangement_selection = 0;
    app.song_pool_scroll = 0;
    app.song_arrangement_scroll = 0;
    app.markers.clear();
}

pub(super) fn run(
    app: &mut App,
    ops: Vec<OperationRequest>,
) -> Result<OperationOutput, OperationError> {
    execute(app, OperationRequest::ApplyOps { ops })
}

pub(super) fn song(app: &App) -> &Song {
    app.song.as_ref().expect("open song")
}

pub(super) fn pattern_name(app: &App, id: PatternId) -> String {
    song(app).pattern(id).expect("pattern").name.clone()
}
