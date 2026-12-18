//! Revision-keyed derived cache for the shared play-range duration: compile
//! budget at the status line and `get_song_duration` read seam, plus failure
//! caching and cached-vs-fresh parity.

use super::derived_duration_support::{duration_app, duration_facts};
use crate::ui::operations::song_duration::measure;
use crate::ui::operations::{OperationRequest, execute};
use crate::ui::test_support::{draw, full_song_compiles, reset_full_song_compiles};

#[test]
fn repeated_frames_status_and_reads_add_at_most_one_compile() {
    let (_directory, mut app, _id) = duration_app();
    reset_full_song_compiles();

    for _ in 0..3 {
        let _ = draw(&mut app, 120, 30);
    }
    assert_eq!(
        full_song_compiles(),
        1,
        "repeated status renders compile once"
    );

    let first = duration_facts(&mut app);
    let second = duration_facts(&mut app);
    assert_eq!(full_song_compiles(), 1, "repeated API reads add no compile");
    assert_eq!(first, second);
    assert_eq!(first.estimated_seconds, 2.0);

    let fresh = measure(app.song().expect("song")).expect("fresh");
    assert_eq!(first, fresh, "cached results match fresh calculation");
    let _ = draw(&mut app, 120, 30);
    let _ = app.status_text();
    assert_eq!(
        full_song_compiles(),
        2,
        "only the fresh comparison compiled"
    );
}

#[test]
fn invalid_play_range_adds_no_compile_and_caches_failure() {
    let (_directory, mut app, _id) = duration_app();
    let song = app.song.as_mut().expect("song");
    song.playback.play_end = 7;
    app.mark_edited();
    reset_full_song_compiles();

    let error =
        execute(&mut app, OperationRequest::GetSongDuration).expect_err("invalid range refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(error.message().contains("play range"), "{error:?}");
    assert_eq!(
        full_song_compiles(),
        0,
        "range validation fails before compile"
    );

    let status = app.status_text();
    assert!(
        !status.contains('~'),
        "omits unmeasurable duration: {status}"
    );
    assert_eq!(full_song_compiles(), 0);
    let second = execute(&mut app, OperationRequest::GetSongDuration).expect_err("still refuses");
    assert_eq!(full_song_compiles(), 0);
    assert_eq!(second.message(), error.message());

    let fresh = measure(app.song().expect("song")).expect_err("fresh refuses");
    assert_eq!(error.message(), fresh, "cached failure equals fresh reason");
}

#[test]
fn compile_failure_is_cached_for_status_and_api_reads() {
    let (_directory, mut app, _id) = duration_app();
    app.song
        .as_mut()
        .expect("song")
        .arrangement
        .clone_from(&vec![999]);
    app.mark_edited();
    reset_full_song_compiles();

    let status = app.status_text();
    assert!(
        !status.contains('~'),
        "compile failure omits figure: {status}"
    );
    assert_eq!(full_song_compiles(), 1, "first measurement compiles once");

    let error =
        execute(&mut app, OperationRequest::GetSongDuration).expect_err("compile failure refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(error.message().contains("999"), "{error:?}");
    assert_eq!(full_song_compiles(), 1, "API read reuses cached failure");

    let _ = app.status_text();
    let second = execute(&mut app, OperationRequest::GetSongDuration)
        .expect_err("compile failure still refuses");
    assert_eq!(
        full_song_compiles(),
        1,
        "repeated frames and reads add no compile"
    );
    assert_eq!(second.message(), error.message());
    let fresh = measure(app.song().expect("song")).expect_err("fresh fails");
    assert_eq!(error.message(), fresh, "cached failure equals fresh reason");
}
