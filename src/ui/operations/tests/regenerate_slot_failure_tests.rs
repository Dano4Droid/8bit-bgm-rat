//! `regenerate_arrangement_slot` failure isolation: invalid slots, dangling
//! pattern ids and payload/generation failures mutate nothing.

use super::generator_tests::generated_app;
use super::regenerate_slot_tests::{slot_regen, source_pattern_mut};
use crate::generator::FreezeToken;
use crate::model::note::LaneNote;
use crate::model::step::{Lane, LaneStep};
use crate::ui::operations::{RegenOverrides, execute};

#[test]
fn invalid_slot_and_invalid_payloads_reject_validation_failed_and_mutate_nothing() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let sibling = ids[1];
    app.song.as_mut().expect("song").arrangement = vec![id, sibling];
    let before_song = app.song.clone();
    app.undo.clear();
    app.dirty = false;
    for (request, needle) in [
        (slot_regen(2, false, None, false, None, Vec::new()), "slot"),
        (
            slot_regen(
                0,
                false,
                None,
                false,
                Some(RegenOverrides {
                    bass: Some(99_999),
                    ..RegenOverrides::default()
                }),
                Vec::new(),
            ),
            "overrides.bass",
        ),
        (
            slot_regen(
                0,
                false,
                None,
                false,
                None,
                vec![FreezeToken::Lane(Lane::Melody), FreezeToken::Channel(1)],
            ),
            "freeze",
        ),
    ] {
        let error = execute(&mut app, request).expect_err("invalid slot request rejects");
        assert_eq!(error.code(), "validation_failed");
        assert!(error.message().contains(needle), "{}", error.message());
        assert_eq!(app.song, before_song);
        assert!(app.undo.is_empty());
        assert!(!app.dirty);
    }
}

#[test]
fn dangling_slot_pattern_and_frozen_melody_without_pitches_mutate_nothing() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    {
        let song = app.song.as_mut().expect("song");
        song.arrangement = vec![999_999];
    }
    let dangling_before = app.song.clone();
    app.undo.clear();
    app.dirty = false;
    let error = execute(
        &mut app,
        slot_regen(0, false, None, false, None, Vec::new()),
    )
    .expect_err("dangling pattern rejects");
    assert_eq!(error.code(), "validation_failed");
    assert!(error.message().contains("slot"), "{}", error.message());
    assert_eq!(app.song, dangling_before);
    assert!(app.undo.is_empty());
    assert!(!app.dirty);

    app.song.as_mut().expect("song").arrangement = vec![id];
    for step in &mut source_pattern_mut(&mut app, id).steps {
        step.melody = LaneStep {
            note: LaneNote::Hold,
            tone: None,
            volume: None,
            gate: None,
        };
    }
    let empty_before = app.song.clone();
    let error = execute(
        &mut app,
        slot_regen(0, false, None, false, None, vec![FreezeToken::Channel(1)]),
    )
    .expect_err("frozen melody without pitches rejects");
    assert_eq!(error.code(), "validation_failed");
    assert!(error.message().contains("melody"), "{}", error.message());
    assert_eq!(app.song, empty_before);
    assert!(app.undo.is_empty());
    assert!(!app.dirty);
}
