//! Revision-keyed cached full song analysis and compile-free loop seam:
//! compile budget across frames, reads and popups, failure caching, the
//! unmeasurable outcome, and cached-vs-fresh parity.

use super::derived_analysis_support::{
    analysis_app, analyze, compile_failing_analysis_app, draw_song_page, fresh_seam,
};
use super::song_warnings_support::page_text;
use crate::ui::operations::song_analysis::{self, seam_line};
use crate::ui::operations::song_duration;
use crate::ui::operations::{OperationOutput, OperationRequest, execute};
use crate::ui::test_support::{draw, full_song_compiles, reset_full_song_compiles};

#[test]
fn repeated_frames_reads_and_popup_add_at_most_one_compile_and_match_fresh() {
    let (_directory, mut app, _id) = analysis_app();
    reset_full_song_compiles();

    for _ in 0..3 {
        let _ = draw(&mut app, 120, 40);
    }
    assert_eq!(
        full_song_compiles(),
        1,
        "repeated Song page frames compile once through the status duration"
    );

    let first = analyze(&mut app);
    assert!(first.duration.is_some());
    assert!(first.loop_seam.is_some(), "fixture has an Am loop seam");
    assert_eq!(
        full_song_compiles(),
        1,
        "analysis reuses the shared duration outcome"
    );
    assert_eq!(analyze(&mut app), first);
    let output = execute(&mut app, OperationRequest::GetSongDuration).expect("duration read");
    let OperationOutput::SongDuration(facts) = output else {
        panic!("expected duration facts");
    };
    assert_eq!(first.duration.as_ref(), Some(&facts));
    assert_eq!(
        full_song_compiles(),
        1,
        "duration and analysis share one compile"
    );

    app.warnings_open = true;
    let _ = page_text(&mut app, 120, 40);
    app.warnings_open = false;
    let _ = app.status_text();
    assert_eq!(
        full_song_compiles(),
        1,
        "popup and status reuse the cached revision"
    );

    let song = app.song().expect("open song");
    let fresh_duration = song_duration::measure(song).ok();
    let fresh = song_analysis::analyze(song, fresh_duration);
    assert_eq!(first, fresh, "cached analysis matches fresh calculation");
    assert_eq!(first.loop_seam, fresh_seam(&app));

    reset_full_song_compiles();
    let _ = draw(&mut app, 120, 40);
    app.warnings_open = true;
    let _ = page_text(&mut app, 120, 40);
    app.warnings_open = false;
    assert_eq!(analyze(&mut app), first);
    assert_eq!(
        full_song_compiles(),
        0,
        "subsequent frames, popup and reads add no compile"
    );
}

#[test]
fn song_page_frame_with_seam_warning_totals_at_most_one_compile() {
    let (_directory, mut app, _id) = analysis_app();
    reset_full_song_compiles();

    let page = page_text(&mut app, 120, 40);
    assert!(
        page.contains("loop seam: same chord (Am) across loop seam"),
        "header shows the seam warning: {page}"
    );
    assert_eq!(
        full_song_compiles(),
        1,
        "the seam adds no compile beyond the shared status duration measurement"
    );

    reset_full_song_compiles();
    for _ in 0..3 {
        let page = page_text(&mut app, 120, 40);
        assert!(page.contains("loop seam:"));
    }
    assert_eq!(full_song_compiles(), 0, "repeated frames add no compile");
}

#[test]
fn header_seam_is_compile_free_without_analysis_or_duration() {
    let (_directory, mut app, _id) = analysis_app();
    reset_full_song_compiles();

    let page = draw_song_page(&mut app, 120, 40);
    assert!(
        page.contains("loop seam: same chord (Am) across loop seam"),
        "header shows the seam warning: {page}"
    );
    assert_eq!(
        full_song_compiles(),
        0,
        "the Song header seam reads the pure compile-free calculation"
    );
}

#[test]
fn unmeasurable_song_nulls_duration_with_no_compile_and_caches_outcome() {
    let (_directory, mut app, _id) = analysis_app();
    app.song.as_mut().expect("open song").playback.play_end = 7;
    app.mark_edited();
    reset_full_song_compiles();

    let first = analyze(&mut app);
    assert!(first.duration.is_none(), "invalid range is unmeasurable");
    assert!(first.loop_seam.is_none(), "invalid range has no seam");
    assert_eq!(first.patterns.len(), 1, "patterns still listed");
    assert_eq!(
        full_song_compiles(),
        0,
        "range validation fails before compiling"
    );

    let _ = page_text(&mut app, 120, 40);
    app.warnings_open = true;
    let _ = page_text(&mut app, 120, 40);
    app.warnings_open = false;
    let status = app.status_text();
    assert!(!status.contains('~'), "status omits unmeasurable duration");
    let error =
        execute(&mut app, OperationRequest::GetSongDuration).expect_err("invalid range refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(error.message().contains("play range"), "{error:?}");
    assert_eq!(analyze(&mut app), first);
    assert_eq!(
        full_song_compiles(),
        0,
        "repeated frames and reads add no compile"
    );

    let fresh = song_duration::measure(app.song().expect("open song")).expect_err("fresh refuses");
    assert_eq!(error.message(), fresh, "cached failure equals fresh reason");
    let fresh_analysis = song_analysis::analyze(app.song().expect("open song"), None);
    assert_eq!(first, fresh_analysis);
}

#[test]
fn compile_failure_is_cached_for_analysis_gui_and_duration_reads() {
    let (_directory, mut app, _id) = compile_failing_analysis_app();
    reset_full_song_compiles();

    let first = analyze(&mut app);
    assert!(first.duration.is_none(), "compile failure nulls duration");
    assert_eq!(
        first.loop_seam,
        Some(song_analysis::LoopSeam {
            from_slot: 0,
            to_slot: 0,
            warning: "same chord (Am) across loop seam".to_owned(),
        }),
        "the compile-free seam survives a compile failure"
    );
    assert_eq!(
        full_song_compiles(),
        1,
        "first analysis read attempts the compile once"
    );

    let page = page_text(&mut app, 120, 40);
    assert!(
        page.contains(&seam_line(first.loop_seam.as_ref().unwrap())),
        "header still shows the seam: {page}"
    );
    app.warnings_open = true;
    let popup = page_text(&mut app, 120, 40);
    app.warnings_open = false;
    assert!(
        popup.contains("melody lane empty"),
        "popup lists analysis warnings: {popup}"
    );
    let status = app.status_text();
    assert!(
        !status.contains('~'),
        "compile failure omits figure: {status}"
    );
    let error =
        execute(&mut app, OperationRequest::GetSongDuration).expect_err("compile failure refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(error.message().contains("no tones"), "{error:?}");
    assert_eq!(analyze(&mut app), first);
    assert_eq!(
        full_song_compiles(),
        1,
        "repeated GUI frames, popup and API reads reuse the cached failure"
    );

    let fresh = song_duration::measure(app.song().expect("open song")).expect_err("fresh fails");
    assert_eq!(error.message(), fresh, "cached failure equals fresh reason");
    let fresh_analysis = song_analysis::analyze(app.song().expect("open song"), None);
    assert_eq!(first, fresh_analysis);

    reset_full_song_compiles();
    let _ = draw(&mut app, 120, 40);
    assert_eq!(analyze(&mut app), first);
    assert_eq!(full_song_compiles(), 0);
}

#[test]
fn status_first_compile_failure_is_reused_by_analysis_and_duration() {
    let (_directory, mut app, _id) = compile_failing_analysis_app();
    reset_full_song_compiles();

    let status = app.status_text();
    assert!(!status.contains('~'));
    assert_eq!(full_song_compiles(), 1, "status compiles once");
    let analysis = analyze(&mut app);
    assert!(analysis.duration.is_none());
    assert_eq!(analysis.loop_seam, fresh_seam(&app));
    let error =
        execute(&mut app, OperationRequest::GetSongDuration).expect_err("compile failure refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(error.message().contains("no tones"), "{error:?}");
    assert_eq!(
        full_song_compiles(),
        1,
        "analysis and duration reuse the cached status failure"
    );
}
