//! Shared fixtures and assertions for cached full song analysis and loop
//! seam tests.

use tempfile::TempDir;

use super::derived_duration_support::{duration_app, duration_app_with_position};
use super::song_warnings_support::page_text;
use crate::model::chord::{ChordMask, ChordSpan};
use crate::model::ids::PatternId;
use crate::ui::App;
use crate::ui::operations::song_analysis::{self, SongAnalysis};
use crate::ui::operations::song_duration;
use crate::ui::operations::{OperationOutput, OperationRequest, execute};
use crate::ui::test_support::{PositionHandle, full_song_compiles, reset_full_song_compiles};

fn add_seam_span(app: &mut App, id: PatternId) {
    let song = app.song.as_mut().expect("open song");
    let pattern = song
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("fixture pattern");
    pattern.chord_spans = vec![ChordSpan {
        loc: 0,
        notes: ChordMask::parse("109039090209").expect("Am mask"),
        base: None,
    }];
    app.mark_edited();
    app.dirty = false;
    app.undo.clear();
    app.redo.clear();
    reset_full_song_compiles();
}

pub(super) fn analysis_app() -> (TempDir, App, PatternId) {
    let (directory, mut app, id) = duration_app();
    add_seam_span(&mut app, id);
    (directory, app, id)
}

pub(super) fn analysis_app_with_position() -> (TempDir, App, PatternId, PositionHandle) {
    let (directory, mut app, id, position) = duration_app_with_position();
    add_seam_span(&mut app, id);
    (directory, app, id, position)
}

/// A song whose seam is visible but whose duration compile fails (no tones).
pub(super) fn compile_failing_analysis_app() -> (TempDir, App, PatternId) {
    let (directory, mut app, id) = analysis_app();
    app.song
        .as_mut()
        .expect("open song")
        .libraries
        .tones
        .clear();
    app.mark_edited();
    app.dirty = false;
    app.undo.clear();
    app.redo.clear();
    reset_full_song_compiles();
    (directory, app, id)
}

pub(super) fn analyze(app: &mut App) -> SongAnalysis {
    let output = execute(app, OperationRequest::AnalyzeSong).expect("analysis read");
    assert_eq!(output.summary(), None, "reads carry no summary");
    let OperationOutput::SongAnalyzed(analysis) = output else {
        panic!("expected an analysis result");
    };
    analysis
}

pub(super) fn fresh_seam(app: &App) -> Option<song_analysis::LoopSeam> {
    song_analysis::loop_seam(app.song().expect("open song"))
}

/// Assert the next analysis read compiles exactly `expected_compiles` times,
/// repeated reads/draws/popups add none, and cached results/seam match fresh
/// calculations and GUI text.
pub(super) fn assert_analysis_refreshed(app: &mut App, expected_compiles: usize) -> SongAnalysis {
    reset_full_song_compiles();
    let first = analyze(app);
    assert_eq!(
        full_song_compiles(),
        expected_compiles,
        "first analysis read compiles once for the refreshed revision"
    );

    reset_full_song_compiles();
    let second = analyze(app);
    assert_eq!(second, first, "repeated analysis read reuses the cache");

    let duration_read = execute(app, OperationRequest::GetSongDuration);
    match &duration_read {
        Ok(OperationOutput::SongDuration(facts)) => {
            assert_eq!(
                first.duration.as_ref(),
                Some(facts),
                "shared duration facts"
            );
        }
        Err(error) => {
            assert!(first.duration.is_none(), "unmeasurable duration is null");
            assert!(
                error.code() == "validation_failed",
                "duration refusal: {error:?}"
            );
            assert!(
                !app.status_text().contains('~'),
                "status omits the unmeasurable figure"
            );
        }
        other => panic!("unexpected duration output {other:?}"),
    }

    let status = app.status_text();
    assert!(!status.is_empty());
    let page = page_text(app, 120, 40);
    let was_open = app.warnings_open;
    app.warnings_open = true;
    let popup = page_text(app, 120, 40);
    app.warnings_open = was_open;
    assert_eq!(
        full_song_compiles(),
        0,
        "repeated reads, status and frames reuse the cached revision"
    );

    let song = app.song().expect("open song");
    let fresh_duration = song_duration::measure(song);
    let fresh = song_analysis::analyze(song, fresh_duration.clone().ok());
    assert_eq!(first, fresh, "cached analysis equals fresh computation");
    assert_eq!(
        first.loop_seam,
        fresh_seam(app),
        "analysis seam equals the pure compile-free seam"
    );
    assert_eq!(
        duration_read
            .map(|_| ())
            .map_err(|error| error.message().to_owned()),
        fresh_duration.map(|_| ()).map_err(|error| error.to_owned()),
        "duration API outcome equals the fresh outcome"
    );

    for warning in fresh
        .patterns
        .iter()
        .flat_map(|pattern| pattern.warnings.iter())
    {
        assert!(popup.contains(warning), "popup lists {warning:?}: {popup}");
    }
    match &fresh.loop_seam {
        Some(seam) => {
            let line = song_analysis::seam_line(seam);
            assert!(page.contains(&line), "header carries {line:?}: {page}");
            assert!(popup.contains(&line), "popup carries {line:?}: {popup}");
        }
        None => {
            assert!(!page.contains("loop seam:"), "header omits seam: {page}");
            assert!(!popup.contains("loop seam:"), "popup omits seam: {popup}");
        }
    }
    reset_full_song_compiles();
    first
}

pub(super) fn assert_bump_analysis_refreshes(
    app: &mut App,
    edit: impl FnOnce(&mut App),
    expected_compiles: usize,
) -> SongAnalysis {
    let revision = app.document_revision();
    edit(app);
    assert!(
        app.document_revision() > revision,
        "committed change bumps revision"
    );
    assert_analysis_refreshed(app, expected_compiles)
}

/// Draw only the Song page content (no status line) through a test terminal.
pub(super) fn draw_song_page(app: &mut App, width: u16, height: u16) -> String {
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height))
        .expect("test terminal");
    terminal
        .draw(|frame| {
            let area = frame.area();
            crate::ui::song::draw(app, frame, area);
        })
        .expect("draw");
    let buffer = terminal.backend().buffer();
    (0..buffer.area.height)
        .map(|y| crate::ui::test_support::row_text(buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}
