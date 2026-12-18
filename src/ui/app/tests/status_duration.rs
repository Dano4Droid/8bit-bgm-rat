//! Transport duration (ticket 02) at the GUI seam: the status line shows the
//! shared duration facts beside the BPM as `~m:ss`, refreshes through the
//! normal edit hooks, and omits the segment whenever measurement fails.
//! Expected seconds are hand-computed tick totals (120 ticks/second, one
//! slot = 16 steps), never recomputed through the compiler.

use ratatui::crossterm::event::KeyCode;

use super::{app, press_with};
use crate::model::step::Meter;
use crate::ui::test_support::{draw, row_text};

/// A fresh song in the state `duration_app` anchors: speed 240, step 16,
/// 4/4, one empty pattern in one arrangement slot (240 ticks = 2.0 s).
fn duration_app() -> (tempfile::TempDir, crate::ui::App) {
    let (directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().expect("a pool pattern exists");
    let song = app.song.as_mut().expect("open song");
    song.generator.speed = 240;
    song.generator.step = 16;
    song.generator.meter = Meter { num: 4, den: 4 };
    song.arrangement = vec![id];
    song.playback.play_start = 0;
    song.playback.play_end = 0;
    app.mark_edited();
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    (directory, app)
}

/// The status row text of one frame.
fn status_row(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 120, 30);
    row_text(&buffer, 0)
}

fn undo(app: &mut crate::ui::App) {
    press_with(
        app,
        KeyCode::Char('z'),
        ratatui::crossterm::event::KeyModifiers::CONTROL,
    );
}

#[test]
fn valid_arrangement_shows_rounded_duration_beside_the_existing_bpm() {
    let (_directory, mut app) = duration_app();
    let status = status_row(&mut app);
    assert!(status.contains("BPM 120"), "existing BPM first: {status}");
    assert!(status.contains("slot 0"), "{status}");
    assert!(status.contains("step 0"), "{status}");
    assert!(status.contains("audio ready"), "{status}");
    assert!(status.contains("~0:02"), "2.0 s slots: {status}");
}

#[test]
fn a_timing_override_changes_the_displayed_duration() {
    let (_directory, mut app) = duration_app();
    // Speed 120 at step 0: the slot plays 1.0 s instead of 2.0 s.
    app.song.as_mut().expect("song").patterns[0].steps[0].speed = Some(120);
    app.mark_edited();
    let status = status_row(&mut app);
    assert!(status.contains("~0:01"), "override halves it: {status}");
    assert!(!status.contains("~0:02"), "no stale figure: {status}");
}

#[test]
fn the_song_page_header_stays_bpm_only_without_a_second_duration() {
    let (_directory, mut app) = duration_app();
    let buffer = draw(&mut app, 120, 30);
    let page: String = (2u16..24).map(|y| row_text(&buffer, y)).collect();
    assert!(page.contains("BPM 120"), "{page}");
    assert!(
        !page.contains("~0:02"),
        "header must not duplicate it: {page}"
    );
}

#[test]
fn no_open_song_omits_the_duration_segment() {
    let (_directory, mut app) = duration_app();
    app.song = None;
    app.bump_document_revision();
    let status = status_row(&mut app);
    assert!(status.contains("BPM -"), "songless BPM dash: {status}");
    assert!(!status.contains("~"), "no fabricated figure: {status}");
}

#[test]
fn empty_arrangement_omits_the_duration_segment() {
    let (_directory, mut app) = duration_app();
    app.song.as_mut().expect("song").arrangement.clear();
    app.mark_edited();
    let status = status_row(&mut app);
    assert!(status.contains("BPM"), "{status}");
    assert!(!status.contains("~"), "no fabricated figure: {status}");
}

#[test]
fn invalid_play_range_omits_the_duration_segment() {
    let (_directory, mut app) = duration_app();
    app.song.as_mut().expect("song").playback.play_end = 7;
    app.mark_edited();
    let status = status_row(&mut app);
    assert!(status.contains("BPM"), "{status}");
    assert!(!status.contains("~"), "no fabricated figure: {status}");
}

#[test]
fn compile_failure_omits_the_duration_segment() {
    let (_directory, mut app) = duration_app();
    app.song.as_mut().expect("song").arrangement = vec![999];
    app.mark_edited();
    let status = status_row(&mut app);
    assert!(status.contains("BPM"), "{status}");
    assert!(!status.contains("~"), "no fabricated figure: {status}");
}

#[test]
fn the_display_refreshes_after_play_range_and_tempo_edits() {
    let (_directory, mut app) = duration_app();
    let song = app.song.as_mut().expect("song");
    song.arrangement.push(song.patterns[0].id);
    song.playback.play_end = 1;

    app.mark_edited();
    let status = status_row(&mut app);
    assert!(status.contains("~0:04"), "two slots: {status}");

    // Play range shrink, through the edit hook the GUI handle uses.
    let song = app.song.as_mut().expect("song");
    song.playback.play_end = 0;
    app.mark_edited();
    let status = status_row(&mut app);
    assert!(status.contains("~0:02"), "one slot again: {status}");
    assert!(!status.contains("~0:04"), "no stale figure: {status}");

    // Tempo halves the per-slot length (speed 240 → 120: 1.0 s slots).
    let song = app.song.as_mut().expect("song");
    song.generator.speed = 120;
    app.mark_edited();
    let status = status_row(&mut app);
    assert!(status.contains("~0:01"), "tempo moved it: {status}");
}

#[test]
fn undo_restore_refreshes_the_display() {
    let (_directory, mut app) = duration_app();
    let song = app.song.as_mut().expect("song");
    song.arrangement.push(song.patterns[0].id);
    song.playback.play_end = 1;
    app.push_undo();
    app.mark_edited();
    assert!(status_row(&mut app).contains("~0:04"));

    // An edit that shrinks the range, then undoing back to the two-slot state.
    app.song.as_mut().expect("song").playback.play_end = 0;
    app.mark_edited();
    assert!(status_row(&mut app).contains("~0:02"));

    undo(&mut app);
    let status = status_row(&mut app);
    assert!(status.contains("~0:04"), "restored range: {status}");
    assert!(!status.contains("~0:02"), "no stale figure: {status}");
}

#[test]
fn api_song_replacement_refreshes_the_display() {
    let (_directory, mut app) = duration_app();
    // Save the two-slot song, then open a fresh single-slot document over it.
    app.save_to("Replaced", None);
    let song = app.song.as_mut().expect("song");
    song.arrangement.push(song.patterns[0].id);
    song.playback.play_end = 1;
    app.mark_edited();
    assert!(status_row(&mut app).contains("~0:04"));

    crate::ui::operations::execute(
        &mut app,
        crate::ui::operations::OperationRequest::OpenSong {
            name: "Replaced".to_owned(),
            flags: crate::ui::operations::ConfirmFlags {
                discard: true,
                ..crate::ui::operations::ConfirmFlags::none()
            },
        },
    )
    .expect("open over the dirty song");
    let status = status_row(&mut app);
    assert!(status.contains("~0:02"), "single-slot file: {status}");
    assert!(!status.contains("~0:04"), "no stale figure: {status}");
}

#[test]
fn playback_position_and_selection_changes_do_not_alter_the_estimate() {
    let (_directory, mut app) = duration_app();
    let song = app.song.as_mut().expect("song");
    song.arrangement.push(song.patterns[0].id);
    song.playback.play_end = 1;
    app.mark_edited();
    let before = status_row(&mut app);

    app.move_song_selection(1);
    app.arrangement_selection = 1;
    let after = status_row(&mut app);
    assert_eq!(before, after, "selection alone never moves it");
}
