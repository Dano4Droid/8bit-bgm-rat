//! Ticket 04 preview/commit behavior at the GUI render/interaction seam:
//! pinned result blocks, dry-run side-effect freedom, retained warning
//! isolation, commit snapshot/dirty/playback semantics, refusal atomicity and
//! stale targets after undo.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, generated, press, press_with, select_regen_row};
use crate::ui::playback::PlaybackKind;
use crate::ui::regeneration::{RegenerationResult, Row};
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;
use crate::ui::test_support::{Call, CallLog, draw, row_text};

fn frame(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 100, 70);
    (0..70)
        .map(|y| row_text(&buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

fn open_overlay(app: &mut crate::ui::App, id: u64) {
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(id);
    press(app, KeyCode::Char('r'));
    assert!(app.regeneration.is_some(), "r opens the overlay");
}

fn typed_seed(app: &mut crate::ui::App, digits: &str) {
    select_regen_row(app, Row::Seed);
    for ch in digits.chars() {
        press(app, KeyCode::Char(ch));
    }
}

fn preview(app: &mut crate::ui::App) -> RegenerationResult {
    select_regen_row(app, Row::PreviewCandidate);
    press(app, KeyCode::Enter);
    app.regeneration
        .as_ref()
        .unwrap()
        .result
        .clone()
        .expect("preview result")
}

fn commit(app: &mut crate::ui::App) -> RegenerationResult {
    select_regen_row(app, Row::CommitRegeneration);
    press(app, KeyCode::Enter);
    app.regeneration
        .as_ref()
        .unwrap()
        .result
        .clone()
        .expect("commit result")
}

fn candidate_lines(result: &RegenerationResult) -> Vec<String> {
    let pitches = if result.candidate.melody_pitches.is_empty() {
        "none".to_owned()
    } else {
        result
            .candidate
            .melody_pitches
            .iter()
            .map(|pitch| pitch.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    let warnings = if result.candidate.warnings.is_empty() {
        "none".to_owned()
    } else {
        result.candidate.warnings.join("; ")
    };
    vec![
        format!(
            "melody {} onsets  pitches {}",
            result.candidate.melody_onsets, pitches
        ),
        format!("bass {} onsets", result.candidate.bass_onsets),
        format!("sub {} onsets", result.candidate.sub_onsets),
        format!("drums {} onsets", result.candidate.drum_onsets),
        format!("warnings: {warnings}"),
    ]
}

fn stops(log: &CallLog) -> usize {
    log.borrow()
        .iter()
        .filter(|call| matches!(call, Call::Stop))
        .count()
}

#[test]
fn preview_renders_pinned_candidate_lines_with_no_side_effects_or_retained_warning_change() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    let id = app.song.as_ref().unwrap().patterns[0].id;
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(id);
    app.latest_generation_warnings = Some(vec!["retained sentinel warning".to_owned()]);
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.playing, PlaybackKind::Song);
    log.borrow_mut().clear();
    let before = app.song.clone();
    let undo = app.undo.len();
    let dirty = app.is_dirty();
    let warnings_before = app.latest_generation_warnings.clone();

    open_overlay(&mut app, id);
    assert_eq!(app.playing, PlaybackKind::Song, "opening stops nothing");
    typed_seed(&mut app, "55");
    // Set an explicit override so the candidate follows the form.
    select_regen_row(&mut app, Row::Density);
    press(&mut app, KeyCode::Right);
    assert!(
        frame(&mut app)
            .lines()
            .any(|line| line.contains("density") && line.contains('0')),
        "density override renders 0"
    );
    let result = preview(&mut app);
    assert_eq!(result.header, "Preview — seed 55");
    let rendered = frame(&mut app);
    for line in candidate_lines(&result) {
        assert!(
            rendered.contains(&line),
            "rendered result block contains {line:?}:\n{rendered}"
        );
    }
    assert!(
        rendered.contains(&format!("Preview — seed 55")),
        "preview header rendered"
    );

    assert_eq!(app.song, before, "preview changes no document state");
    assert_eq!(app.undo.len(), undo, "preview takes no snapshot");
    assert_eq!(app.is_dirty(), dirty, "preview marks nothing dirty");
    assert_eq!(app.playing, PlaybackKind::Song, "preview stops nothing");
    assert_eq!(stops(&log), 0, "preview emits no stop: {:?}", log.borrow());
    assert_eq!(app.pool_selection, Some(id));
    assert_eq!(
        app.latest_generation_warnings, warnings_before,
        "preview never replaces retained warnings"
    );
    assert!(app.regeneration.is_some(), "preview keeps the overlay open");
}

#[test]
fn commit_keeps_the_overlay_open_with_summary_stats_and_snapshot_dirty_stop_semantics() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    let id = app.song.as_ref().unwrap().patterns[0].id;
    let name = app.song.as_ref().unwrap().pattern(id).unwrap().name.clone();
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(id);
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.playing, PlaybackKind::Song);
    log.borrow_mut().clear();
    let undo = app.undo.len();
    app.dirty = false;

    open_overlay(&mut app, id);
    typed_seed(&mut app, "55");
    select_regen_row(&mut app, Row::Density);
    press(&mut app, KeyCode::Right);
    let preview_result = preview(&mut app);
    log.borrow_mut().clear();
    let commit_result = commit(&mut app);
    assert_eq!(
        commit_result.candidate, preview_result.candidate,
        "commit echoes the preview candidate for the same config"
    );
    assert_eq!(
        commit_result.header,
        format!("Committed — Regenerated pattern \"{name}\"")
    );
    let rendered = frame(&mut app);
    assert!(rendered.contains(&commit_result.header), "{rendered}");
    for line in candidate_lines(&commit_result) {
        assert!(rendered.contains(&line), "committed block has {line:?}");
    }
    assert!(app.regeneration.is_some(), "commit keeps the overlay open");
    assert_eq!(
        app.regeneration.as_ref().unwrap().current(),
        Row::CommitRegeneration
    );
    assert!(app.regeneration.as_ref().unwrap().error.is_none());

    let pattern = app.song.as_ref().unwrap().pattern(id).unwrap();
    assert_eq!(pattern.origin.as_ref().unwrap().seed, 55);
    assert_eq!(app.undo.len(), undo + 1, "success takes one snapshot");
    assert!(app.is_dirty(), "success marks dirty");
    assert_eq!(app.playing, PlaybackKind::Stopped, "success stops playback");
    assert_eq!(stops(&log), 1, "{:?}", log.borrow());
    assert_eq!(
        app.pool_selection,
        Some(id),
        "selection stays on the pattern"
    );
    assert_eq!(
        app.latest_generation_warnings.as_deref(),
        Some(commit_result.candidate.warnings.as_slice()),
        "the shared recording point stores the committed candidate warnings"
    );

    // A successful commit always takes one snapshot and marks dirty even when
    // the regenerated result is identical (keep seed reuses the same seed and
    // the stored origin params).
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.playing, PlaybackKind::Song);
    log.borrow_mut().clear();
    let steps_before = app
        .song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .steps
        .clone();
    let undo = app.undo.len();
    app.dirty = false;
    open_overlay(&mut app, id);
    select_regen_row(&mut app, Row::KeepSeed);
    press(&mut app, KeyCode::Enter);
    let _ = commit(&mut app);
    let steps_after = app
        .song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .steps
        .clone();
    assert_eq!(
        steps_after, steps_before,
        "keep seed reused the identical result"
    );
    assert_eq!(app.undo.len(), undo + 1, "identical commit still snapshots");
    assert!(app.is_dirty(), "identical commit still marks dirty");
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert_eq!(stops(&log), 1, "identical commit still applies stop rules");

    // Validation refusal changes nothing and takes no snapshot.
    let song_before = app.song.clone();
    let undo_before = app.undo.len();
    let dirty_before = app.is_dirty();
    let playing_before = app.playing;
    select_regen_row(&mut app, Row::FreezeMelody);
    press(&mut app, KeyCode::Enter);
    select_regen_row(&mut app, Row::FreezeChannel1);
    press(&mut app, KeyCode::Enter);
    select_regen_row(&mut app, Row::CommitRegeneration);
    press(&mut app, KeyCode::Enter);
    let state = app.regeneration.as_ref().unwrap();
    let error = state.error.clone().expect("duplicate freeze refused");
    assert!(error.contains("freeze"), "{error}");
    assert!(state.result.is_none());
    assert!(frame(&mut app).contains(&error), "error is inline");
    assert_eq!(app.song, song_before, "refusal changes nothing");
    assert_eq!(app.undo.len(), undo_before, "refusal takes no snapshot");
    assert_eq!(app.is_dirty(), dirty_before);
    assert_eq!(app.playing, playing_before);
    assert_eq!(app.pool_selection, Some(id));
}

#[test]
fn preview_and_commit_refuse_a_stale_target_after_undo_inline_without_changes() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    let first = app.song.as_ref().unwrap().patterns[0].id;
    app.pool_selection = Some(first);
    // Copy the pattern through the Song page key; the copy pushes one undo
    // snapshot and becomes the selected target.
    press(&mut app, KeyCode::Char('c'));
    let copy = app.pool_selection.expect("copy is selected");
    assert_ne!(copy, first);
    assert!(app.song.as_ref().unwrap().pattern(copy).is_some());
    open_overlay(&mut app, copy);

    // Undo removes the copied target while the overlay stays open on it.
    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert!(
        app.regeneration.is_some(),
        "undo does not close the overlay"
    );
    assert!(
        app.song.as_ref().unwrap().pattern(copy).is_none(),
        "undo removed the target"
    );
    let song_after_undo = app.song.clone();
    let undo = app.undo.len();

    select_regen_row(&mut app, Row::PreviewCandidate);
    press(&mut app, KeyCode::Enter);
    let state = app.regeneration.as_ref().unwrap();
    let error = state.error.clone().expect("stale preview refused");
    assert!(
        error.contains("pattern") && error.contains(&copy.to_string()),
        "{error}"
    );
    assert!(state.result.is_none());
    assert!(frame(&mut app).contains(&error), "stale error is inline");
    assert_eq!(app.song, song_after_undo, "preview changes nothing");
    assert_eq!(app.undo.len(), undo, "preview takes no snapshot");

    select_regen_row(&mut app, Row::CommitRegeneration);
    press(&mut app, KeyCode::Enter);
    let state = app.regeneration.as_ref().unwrap();
    assert!(state.error.is_some(), "stale commit refused");
    assert!(state.result.is_none());
    assert_eq!(app.song, song_after_undo, "commit refusal changes nothing");
    assert_eq!(app.undo.len(), undo, "commit refusal takes no snapshot");
}
