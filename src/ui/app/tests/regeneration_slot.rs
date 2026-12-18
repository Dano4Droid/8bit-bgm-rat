//! Ticket 05: the Regeneration overlay for Song-page arrangement-slot
//! targets. Behavior is asserted through the render/interaction seam and the
//! shared arrangement-slot regeneration operation.

use ratatui::crossterm::event::KeyCode;

use super::{app, click, generated, press, select_regen_row};
use crate::model::ids::PatternId;
use crate::ui::playback::PlaybackKind;
use crate::ui::regeneration::{RegenerationResult, Row};
use crate::ui::screen::{Screen, Tab};
use crate::ui::song::SongPane;
use crate::ui::test_support::{Call, CallLog, draw, row_text};

pub(super) fn frame(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 100, 70);
    (0..70)
        .map(|y| row_text(&buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn clean_baseline(app: &mut crate::ui::App) {
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
}

fn copy_as_sibling(app: &mut crate::ui::App, source: PatternId) -> PatternId {
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(source);
    press(app, KeyCode::Char('c'));
    app.pool_selection.expect("copy is selected")
}

pub(super) fn unique_slot_setup(app: &mut crate::ui::App) -> PatternId {
    generated(app);
    app.tab = Tab::Song;
    let source = app.song.as_ref().unwrap().patterns[0].id;
    {
        let song = app.song.as_mut().unwrap();
        song.arrangement = vec![source];
        song.playback.play_start = 0;
        song.playback.play_end = 0;
    }
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = 0;
    clean_baseline(app);
    source
}

pub(super) fn shared_slot_setup(app: &mut crate::ui::App) -> (PatternId, PatternId) {
    generated(app);
    app.tab = Tab::Song;
    let source = app.song.as_ref().unwrap().patterns[0].id;
    let sibling = copy_as_sibling(app, source);
    assert_ne!(source, sibling);
    {
        let song = app.song.as_mut().unwrap();
        song.arrangement = vec![source, sibling, source];
        song.playback.play_start = 0;
        song.playback.play_end = 2;
    }
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = 0;
    clean_baseline(app);
    (source, sibling)
}

pub(super) fn open_slot_overlay(app: &mut crate::ui::App, slot: usize) {
    app.tab = Tab::Song;
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = slot;
    press(app, KeyCode::Char('r'));
    assert!(app.regeneration.is_some(), "r opens the slot overlay");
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

pub(super) fn find_text(buffer: &ratatui::buffer::Buffer, needle: &str) -> Option<(u16, u16)> {
    let area = buffer.area;
    for y in area.y..area.y + area.height {
        let row = row_text(buffer, y);
        if let Some(index) = row.find(needle) {
            return Some((area.x + index as u16, y));
        }
    }
    None
}

#[test]
fn arrangement_r_and_regenerate_button_open_slot_overlay_and_close_discards_form() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = 0;
    let source = app.song.as_ref().unwrap().arrangement[0];
    let name = app
        .song
        .as_ref()
        .unwrap()
        .pattern(source)
        .unwrap()
        .name
        .clone();
    clean_baseline(&mut app);
    let before = app.song.clone();

    press(&mut app, KeyCode::Char('r'));
    assert!(app.regeneration.is_some(), "r opens the slot overlay");
    assert_eq!(app.current_screen(), Screen::Regeneration);
    let rendered = frame(&mut app);
    assert!(
        rendered.contains(&format!("Regeneration — slot 0 ({name})")),
        "slot title rendered:\n{rendered}"
    );
    for label in [
        "seed",
        "keep seed",
        "Preview candidate",
        "Commit regeneration",
        "Close",
    ] {
        assert!(rendered.contains(label), "{label} rendered in:\n{rendered}");
    }

    // Typing into the form then closing discards the Song-tab form values.
    typed_seed(&mut app, "7");
    assert!(
        frame(&mut app)
            .lines()
            .any(|line| line.contains("seed") && line.contains('7'))
    );
    press(&mut app, KeyCode::Esc);
    assert!(app.regeneration.is_none(), "Esc closes the overlay");
    assert_eq!(app.current_screen(), Screen::Song);
    assert_eq!(app.song_focus, SongPane::Arrangement);
    assert_eq!(app.arrangement_selection, 0);

    press(&mut app, KeyCode::Char('r'));
    assert!(app.regeneration.is_some(), "reopen starts a fresh form");
    let rendered = frame(&mut app);
    assert!(
        rendered
            .lines()
            .any(|line| line.contains("seed") && line.contains("(blank)")),
        "reopened seed is blank:\n{rendered}"
    );
    select_regen_row(&mut app, Row::Close);
    press(&mut app, KeyCode::Enter);
    assert!(
        app.regeneration.is_none(),
        "Close action closes the overlay"
    );
    assert_eq!(app.song, before, "closing has no song side effects");
    assert!(app.undo.is_empty());
    assert!(!app.is_dirty());

    // The arrangement action bar's Regenerate button opens the same target.
    let buffer = draw(&mut app, 100, 30);
    let (x, y) = find_text(&buffer, "[Regenerate]").expect("arrangement bar has Regenerate");
    click(&mut app, x, y);
    assert!(
        app.regeneration.is_some(),
        "Regenerate button opens overlay"
    );
    let rendered = frame(&mut app);
    assert!(
        rendered.contains(&format!("Regeneration — slot 0 ({name})")),
        "slot title rendered:\n{rendered}"
    );
}

#[test]
fn slot_preview_renders_candidate_without_side_effects_or_warning_replacement() {
    let (_directory, mut app, log) = app();
    let _source = unique_slot_setup(&mut app);
    app.latest_generation_warnings = Some(vec!["retained sentinel warning".to_owned()]);
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.playing, PlaybackKind::Song);
    log.borrow_mut().clear();
    let before = app.song.clone();
    let undo = app.undo.len();
    let dirty = app.is_dirty();
    let warnings_before = app.latest_generation_warnings.clone();

    open_slot_overlay(&mut app, 0);
    typed_seed(&mut app, "55");
    select_regen_row(&mut app, Row::Density);
    press(&mut app, KeyCode::Right);
    let result = preview(&mut app);
    assert_eq!(result.header, "Preview — seed 55");
    let rendered = frame(&mut app);
    assert!(rendered.contains("Preview — seed 55"), "{rendered}");
    for line in candidate_lines(&result) {
        assert!(
            rendered.contains(&line),
            "result block has {line:?}:\n{rendered}"
        );
    }

    assert_eq!(app.song, before, "preview changes no document state");
    assert_eq!(app.undo.len(), undo, "preview takes no snapshot");
    assert_eq!(app.is_dirty(), dirty, "preview marks nothing dirty");
    assert_eq!(app.playing, PlaybackKind::Song, "preview stops nothing");
    assert_eq!(stops(&log), 0, "preview emits no stop");
    assert_eq!(
        app.latest_generation_warnings, warnings_before,
        "preview never replaces retained warnings"
    );
    assert_eq!(app.arrangement_selection, 0);
    assert!(app.regeneration.is_some(), "preview keeps the overlay open");
}

#[test]
fn unique_slot_commit_regenerates_in_place_with_snapshot_dirty_stop_and_slot_selection() {
    let (_directory, mut app, log) = app();
    let source = unique_slot_setup(&mut app);
    let name = app
        .song
        .as_ref()
        .unwrap()
        .pattern(source)
        .unwrap()
        .name
        .clone();
    app.pool_selection = None;
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.playing, PlaybackKind::Song);
    log.borrow_mut().clear();
    let undo = app.undo.len();
    let pool_len = app.song.as_ref().unwrap().patterns.len();

    open_slot_overlay(&mut app, 0);
    typed_seed(&mut app, "55");
    select_regen_row(&mut app, Row::Density);
    press(&mut app, KeyCode::Right);
    let preview_result = preview(&mut app);
    log.borrow_mut().clear();
    let result = commit(&mut app);
    assert_eq!(
        result.header,
        format!("Committed — Regenerated pattern \"{name}\" at arrangement slot 0")
    );
    assert_eq!(result.candidate, preview_result.candidate);
    let rendered = frame(&mut app);
    assert!(rendered.contains(&result.header), "{rendered}");
    for line in candidate_lines(&result) {
        assert!(rendered.contains(&line), "committed block has {line:?}");
    }

    let song = app.song.as_ref().unwrap();
    assert_eq!(song.patterns.len(), pool_len, "unique slot pool unchanged");
    assert_eq!(song.arrangement, vec![source], "slot reference unchanged");
    let pattern = song.pattern(source).unwrap();
    assert_eq!(pattern.origin.as_ref().unwrap().seed, 55);
    assert_eq!(app.undo.len(), undo + 1, "success takes one snapshot");
    assert!(app.is_dirty(), "success marks dirty");
    assert_eq!(app.playing, PlaybackKind::Stopped, "success stops playback");
    assert_eq!(stops(&log), 1, "{:?}", log.borrow());
    assert_eq!(
        app.arrangement_selection, 0,
        "arrangement selection stays on slot"
    );
    assert_eq!(
        app.pool_selection, None,
        "in-place slot commit leaves pool selection as-is"
    );
    assert_eq!(
        app.latest_generation_warnings.as_deref(),
        Some(result.candidate.warnings.as_slice())
    );
    assert!(app.regeneration.is_some(), "commit keeps the overlay open");
}

#[test]
fn shared_slot_commit_clones_repoints_only_slot_and_selects_new_clone() {
    let (_directory, mut app, log) = app();
    let (source, sibling) = shared_slot_setup(&mut app);
    let source_name = app
        .song
        .as_ref()
        .unwrap()
        .pattern(source)
        .unwrap()
        .name
        .clone();
    let expected_name = format!("{source_name}*");
    let max_id = app
        .song
        .as_ref()
        .unwrap()
        .patterns
        .iter()
        .map(|pattern| pattern.id)
        .max()
        .unwrap();
    let source_before = app.song.as_ref().unwrap().pattern(source).cloned();
    let sibling_before = app.song.as_ref().unwrap().pattern(sibling).cloned();
    let pool_len = app.song.as_ref().unwrap().patterns.len();
    app.pool_selection = Some(sibling);
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.playing, PlaybackKind::Song);
    log.borrow_mut().clear();
    let undo = app.undo.len();

    open_slot_overlay(&mut app, 2);
    typed_seed(&mut app, "77");
    let preview_result = preview(&mut app);
    log.borrow_mut().clear();
    let result = commit(&mut app);
    assert_eq!(
        result.header,
        format!("Committed — Regenerated pattern \"{expected_name}\" at arrangement slot 2")
    );
    assert_eq!(result.candidate, preview_result.candidate);
    let rendered = frame(&mut app);
    assert!(rendered.contains(&result.header), "{rendered}");
    for line in candidate_lines(&result) {
        assert!(rendered.contains(&line), "committed block has {line:?}");
    }

    let song = app.song.as_ref().unwrap();
    let clone_id = max_id + 1;
    assert_eq!(
        song.arrangement,
        vec![source, sibling, clone_id],
        "only the target slot is repointed"
    );
    assert_eq!(song.patterns.len(), pool_len + 1, "one clone appended");
    assert_eq!(song.patterns.last().unwrap().id, clone_id, "max id + 1");
    assert_eq!(song.patterns.last().unwrap().name, expected_name);
    assert_eq!(
        song.pattern(source).cloned(),
        source_before,
        "source pattern untouched"
    );
    assert_eq!(
        song.pattern(sibling).cloned(),
        sibling_before,
        "sibling pattern untouched"
    );
    let clone = song.pattern(clone_id).unwrap();
    assert_eq!(clone.origin.as_ref().unwrap().seed, 77);
    assert_eq!(app.undo.len(), undo + 1, "success takes one snapshot");
    assert!(app.is_dirty(), "success marks dirty");
    assert_eq!(app.playing, PlaybackKind::Stopped, "success stops playback");
    assert_eq!(stops(&log), 1, "{:?}", log.borrow());
    assert_eq!(
        app.arrangement_selection, 2,
        "arrangement selection stays on slot"
    );
    assert_eq!(
        app.pool_selection,
        Some(clone_id),
        "new clone selected in pool"
    );
    assert_eq!(
        app.latest_generation_warnings.as_deref(),
        Some(result.candidate.warnings.as_slice())
    );
    assert!(app.regeneration.is_some(), "commit keeps the overlay open");
}
