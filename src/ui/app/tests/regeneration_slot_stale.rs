//! Ticket 05: stale-target and empty-target behavior for arrangement-slot
//! Regeneration overlays.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::regeneration_slot_support::{
    clean_baseline, find_text, frame, open_slot_overlay, shared_slot_setup, unique_slot_setup,
};
use super::{app, click, generated, press, press_with, select_regen_row};
use crate::model::ids::PatternId;
use crate::ui::operations::{OperationRequest, execute};
use crate::ui::regeneration::Row;
use crate::ui::screen::{Screen, Tab};
use crate::ui::song::SongPane;
use crate::ui::test_support::draw;

#[test]
fn slot_preview_and_commit_refuse_a_slot_that_now_references_another_pattern() {
    let (_directory, mut app, _log) = app();
    let (source, sibling) = shared_slot_setup(&mut app);
    expect_slot_change_refuses(&mut app, source, sibling, 0);
}

fn expect_slot_change_refuses(
    app: &mut crate::ui::App,
    source: PatternId,
    replacement: PatternId,
    slot: usize,
) {
    {
        let song = app.song.as_mut().unwrap();
        song.arrangement = vec![source, replacement];
        song.playback.play_start = 0;
        song.playback.play_end = 1;
    }
    clean_baseline(app);
    open_slot_overlay(app, slot);
    execute(
        app,
        OperationRequest::ReplaceArrangementReference {
            pattern_id: replacement,
            slot,
        },
    )
    .expect("slot now references another pattern");
    let after_change = app.song.clone();
    let undo = app.undo.len();
    let dirty = app.is_dirty();
    let playing = app.playing;

    select_regen_row(app, Row::PreviewCandidate);
    press(app, KeyCode::Enter);
    let state = app.regeneration.as_ref().unwrap();
    let error = state.error.clone().expect("stale preview refused");
    assert!(
        error.contains("slot") && error.contains(&format!("pattern {source}")),
        "{error}"
    );
    assert!(state.result.is_none());
    assert!(frame(app).contains(&error), "stale error is inline");
    assert_eq!(app.song, after_change, "preview changes nothing");
    assert_eq!(app.undo.len(), undo, "preview takes no snapshot");
    assert_eq!(app.is_dirty(), dirty);
    assert_eq!(app.playing, playing);

    select_regen_row(app, Row::CommitRegeneration);
    press(app, KeyCode::Enter);
    let state = app.regeneration.as_ref().unwrap();
    assert!(state.error.is_some(), "stale commit refused");
    assert!(state.result.is_none());
    assert_eq!(app.song, after_change, "commit refusal changes nothing");
    assert_eq!(app.undo.len(), undo, "commit refusal takes no snapshot");
    assert_eq!(app.is_dirty(), dirty);
    assert_eq!(app.playing, playing);
}

#[test]
fn slot_preview_and_commit_refuse_removed_or_missing_targets_without_changes() {
    // The slot itself was removed while the overlay stayed open.
    let (_directory, mut app, _log) = app();
    let _source = unique_slot_setup(&mut app);
    open_slot_overlay(&mut app, 0);
    execute(
        &mut app,
        OperationRequest::RemoveArrangementSlot { slot: 0 },
    )
    .expect("slot removed");
    let after_removal = app.song.clone();
    let undo = app.undo.len();
    let dirty = app.is_dirty();
    select_regen_row(&mut app, Row::PreviewCandidate);
    press(&mut app, KeyCode::Enter);
    let error = app
        .regeneration
        .as_ref()
        .unwrap()
        .error
        .clone()
        .expect("missing slot refused");
    assert!(error.contains("slot 0"), "{error}");
    assert_eq!(app.song, after_removal);
    assert_eq!(app.undo.len(), undo);
    assert_eq!(app.is_dirty(), dirty);
    select_regen_row(&mut app, Row::CommitRegeneration);
    press(&mut app, KeyCode::Enter);
    assert!(app.regeneration.as_ref().unwrap().error.is_some());
    assert_eq!(app.song, after_removal);
    assert_eq!(app.undo.len(), undo);

    // The captured source pattern is gone from the pool while the slot id
    // still points at it.
    let (_directory, mut app, _log) = super::app();
    let source = unique_slot_setup(&mut app);
    open_slot_overlay(&mut app, 0);
    app.song
        .as_mut()
        .unwrap()
        .patterns
        .retain(|pattern| pattern.id != source);
    let after_delete = app.song.clone();
    let undo = app.undo.len();
    let dirty = app.is_dirty();
    select_regen_row(&mut app, Row::PreviewCandidate);
    press(&mut app, KeyCode::Enter);
    let error = app
        .regeneration
        .as_ref()
        .unwrap()
        .error
        .clone()
        .expect("missing pattern refused");
    assert!(
        error.contains(&format!("pattern {source}")) && error.contains("missing"),
        "{error}"
    );
    assert_eq!(app.song, after_delete);
    assert_eq!(app.undo.len(), undo);
    assert_eq!(app.is_dirty(), dirty);
    select_regen_row(&mut app, Row::CommitRegeneration);
    press(&mut app, KeyCode::Enter);
    assert!(app.regeneration.as_ref().unwrap().error.is_some());
    assert_eq!(app.song, after_delete);
    assert_eq!(app.undo.len(), undo);
}

#[test]
fn empty_arrangement_opens_no_slot_overlay() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = 0;
    app.song.as_mut().unwrap().arrangement.clear();
    press(&mut app, KeyCode::Char('r'));
    assert!(app.regeneration.is_none(), "no slot target, no overlay");
    let buffer = draw(&mut app, 100, 30);
    let (x, y) = find_text(&buffer, "[Regenerate]").expect("arrangement bar has Regenerate");
    click(&mut app, x, y);
    assert!(
        app.regeneration.is_none(),
        "button opens nothing without a slot"
    );
    assert_eq!(app.current_screen(), Screen::Song);
}

#[test]
fn undo_while_a_slot_overlay_is_open_turns_the_target_stale_without_changes() {
    let (_directory, mut app, _log) = app();
    let (source, sibling) = shared_slot_setup(&mut app);
    // Replace slot 0 with the sibling (pushing one snapshot), open the
    // overlay on the sibling, then undo back to the source while it is open.
    execute(
        &mut app,
        OperationRequest::ReplaceArrangementReference {
            pattern_id: sibling,
            slot: 0,
        },
    )
    .expect("slot switch");
    app.tab = Tab::Song;
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = 0;
    press(&mut app, KeyCode::Char('r'));
    assert!(app.regeneration.is_some());
    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert!(
        app.regeneration.is_some(),
        "undo does not close the overlay"
    );
    assert_eq!(
        app.song.as_ref().unwrap().arrangement[0],
        source,
        "undo moved a different pattern into the slot"
    );
    let after_undo = app.song.clone();
    let undo = app.undo.len();
    let dirty = app.is_dirty();
    let playing = app.playing;

    select_regen_row(&mut app, Row::PreviewCandidate);
    press(&mut app, KeyCode::Enter);
    let error = app
        .regeneration
        .as_ref()
        .unwrap()
        .error
        .clone()
        .expect("stale preview refused after undo");
    assert!(
        error.contains("slot 0") && error.contains(&format!("pattern {sibling}")),
        "{error}"
    );
    assert!(app.regeneration.as_ref().unwrap().result.is_none());
    assert_eq!(app.song, after_undo, "preview changes nothing");
    assert_eq!(app.undo.len(), undo);
    assert_eq!(app.is_dirty(), dirty);
    assert_eq!(app.playing, playing);

    select_regen_row(&mut app, Row::CommitRegeneration);
    press(&mut app, KeyCode::Enter);
    assert!(app.regeneration.as_ref().unwrap().error.is_some());
    assert!(app.regeneration.as_ref().unwrap().result.is_none());
    assert_eq!(app.song, after_undo, "commit changes nothing");
    assert_eq!(app.undo.len(), undo);
    assert_eq!(app.is_dirty(), dirty);
    assert_eq!(app.playing, playing);
}
