//! `regenerate_arrangement_slot` dry-run identity, one-snapshot lifecycle
//! with undo/redo, and apply_ops membership.

use super::generator_tests::generated_app;
use super::regenerate_freeze_tests::source;
use super::regenerate_slot_tests::{single_pitch_melody, slot_regen, song, source_pattern_mut};
use crate::generator::FreezeToken;
use crate::model::layout::Layout;
use crate::model::note::LaneNote;
use crate::model::step::{Lane, LaneStep};
use crate::ui::operations::{
    OperationClass, OperationOutput, OperationRequest, RegenOverrides, execute,
};
use crate::ui::playback::PlaybackKind;
use crate::ui::strip::{StepNote, StepView};

#[test]
fn dry_run_previews_after_freeze_with_prospective_identity_and_no_side_effects() {
    let (_directory, mut app, ids) = generated_app();
    let source_id = ids[0];
    let max_id = song(&app)
        .patterns
        .iter()
        .map(|pattern| pattern.id)
        .max()
        .expect("pool");
    app.song.as_mut().expect("song").arrangement = vec![source_id, source_id];
    single_pitch_melody(&mut app, source_id, 30);
    let prospective_id = max_id + 1;
    let source_name = source(&app, source_id).name.clone();
    let prospective_name = format!("{source_name}*");
    let before_song = app.song.clone();
    app.undo.clear();
    app.dirty = false;
    app.markers.update(Some(&StepView {
        slot: 0,
        step: 0,
        lanes: vec![(Lane::Bass, StepNote::Pitch(36))],
    }));
    app.pool_selection = Some(source_id);
    app.open_tracker_for_selection();
    app.tracker.as_mut().expect("tracker").lanes = vec![Lane::Melody];
    app.playing = PlaybackKind::Song;

    let overrides = Some(RegenOverrides {
        melo_density: Some(0),
        ..RegenOverrides::default()
    });
    let dry = execute(
        &mut app,
        slot_regen(
            1,
            false,
            Some(8),
            true,
            overrides,
            vec![FreezeToken::Channel(1)],
        ),
    )
    .expect("shared slot dry run");
    let OperationOutput::ArrangementSlotRegenerationPreviewed {
        slot,
        source_pattern_id,
        seed,
        candidate,
    } = dry.clone()
    else {
        panic!("expected a slot preview");
    };
    assert_eq!(slot, 1);
    assert_eq!(source_pattern_id, source_id);
    assert_eq!(seed, 8);
    assert_eq!(candidate.melody_onsets, 1);
    assert_eq!(candidate.melody_pitches, vec![30]);
    assert_eq!(
        candidate.warnings,
        [format!(
            "pattern {prospective_id} ({prospective_name}): single-pitch melody"
        )],
        "shared dry-run warnings use the prospective clone identity"
    );
    assert_eq!(dry.summary(), None);
    assert_eq!(app.song, before_song, "dry run mutates nothing");
    assert!(app.undo.is_empty());
    assert!(!app.dirty);
    assert_eq!(app.playing, PlaybackKind::Song, "no playback stop");
    assert!(
        app.markers
            .encodings()
            .iter()
            .any(|(lane, _)| *lane == Lane::Bass),
        "markers untouched"
    );
    assert_eq!(
        app.tracker.as_ref().expect("tracker").lanes,
        vec![Lane::Melody],
        "tracker lanes untouched"
    );

    let commit = execute(
        &mut app,
        slot_regen(
            1,
            false,
            Some(8),
            false,
            overrides,
            vec![FreezeToken::Channel(1)],
        ),
    )
    .expect("shared slot commit");
    let OperationOutput::ArrangementSlotRegenerated {
        pattern_id,
        cloned,
        name,
        candidate: commit_candidate,
        ..
    } = commit
    else {
        panic!("expected a slot commit");
    };
    assert!(cloned);
    assert_eq!(pattern_id, prospective_id);
    assert_eq!(name, prospective_name);
    assert_eq!(
        commit_candidate.warnings, candidate.warnings,
        "commit warnings match the dry-run candidate"
    );
    assert_eq!(
        commit_candidate, candidate,
        "the commit echoes the candidate the preview promised"
    );
}

#[test]
fn dry_run_unique_source_warning_uses_source_identity() {
    let (_directory, mut app, ids) = generated_app();
    let source_id = ids[0];
    app.song.as_mut().expect("song").arrangement = vec![source_id];
    single_pitch_melody(&mut app, source_id, 30);
    let name = source(&app, source_id).name.clone();
    let dry = execute(
        &mut app,
        slot_regen(0, false, Some(8), true, None, vec![FreezeToken::Channel(1)]),
    )
    .expect("unique slot dry run");
    let OperationOutput::ArrangementSlotRegenerationPreviewed { candidate, .. } = dry else {
        panic!("expected a slot preview");
    };
    assert_eq!(
        candidate.warnings,
        [format!("pattern {source_id} ({name}): single-pitch melody")]
    );
}

#[test]
fn shared_clone_lifecycle_stops_transport_clears_markers_and_undo_redoes_both() {
    let (_directory, mut app, ids) = generated_app();
    let source_id = ids[0];
    {
        let song = app.song.as_mut().expect("song");
        song.arrangement = vec![source_id, source_id];
        let source = song
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == source_id)
            .expect("pattern");
        source.layout = Some(Layout::SUB_DRUMS);
    }
    let before_song = app.song.clone();
    app.undo.clear();
    app.dirty = false;
    app.markers.update(Some(&StepView {
        slot: 0,
        step: 0,
        lanes: vec![(Lane::Bass, StepNote::Pitch(36))],
    }));
    app.pool_selection = Some(source_id);
    app.open_tracker_for_selection();
    app.tracker.as_mut().expect("tracker").lanes = vec![Lane::Melody];
    app.playing = PlaybackKind::Song;

    execute(
        &mut app,
        slot_regen(
            1,
            false,
            Some(9),
            false,
            Some(RegenOverrides {
                layout: Some(Layout::REVERB),
                ..RegenOverrides::default()
            }),
            Vec::new(),
        ),
    )
    .expect("shared clone commit");
    let new_id = song(&app).arrangement[1];
    assert_ne!(new_id, source_id);
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(
        app.markers
            .encodings()
            .iter()
            .all(|(lane, _)| *lane != Lane::Bass)
    );
    assert_eq!(
        app.tracker.as_ref().expect("tracker").lanes,
        vec![Lane::Melody, Lane::Bass, Lane::Sub, Lane::Drums],
        "tracker display lanes refresh for the pattern it shows"
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    let committed = app.song.clone();

    app.undo();
    assert_eq!(
        app.song, before_song,
        "undo restores the pool and the arrangement slot together"
    );
    app.redo();
    assert_eq!(
        app.song, committed,
        "redo restores the variant and repointed slot together"
    );
}

#[test]
fn slot_regeneration_classifies_as_document_mutation_and_joins_apply_ops_batching() {
    let request = slot_regen(0, false, None, false, None, Vec::new());
    assert_eq!(request.classification(), OperationClass::DocumentMutation);
    assert_eq!(request.name(), "regenerate_arrangement_slot");

    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    app.song.as_mut().expect("song").arrangement = vec![id];
    app.undo.clear();
    app.dirty = false;
    let result = execute(
        &mut app,
        OperationRequest::ApplyOps {
            ops: vec![slot_regen(0, false, Some(6), false, None, Vec::new())],
        },
    )
    .expect("batch runs");
    assert_eq!(result.summary().as_deref(), Some("Applied 1 operation"));
    let OperationOutput::OperationsApplied { results } = result else {
        panic!("expected batch results");
    };
    assert_eq!(results.len(), 1);
    assert!(matches!(
        results[0],
        OperationOutput::ArrangementSlotRegenerated {
            slot: 0,
            pattern_id,
            cloned: false,
            ..
        } if pattern_id == id
    ));
    assert_eq!(
        results[0].summary(),
        Some(format!(
            "Regenerated pattern \"{}\" at arrangement slot 0",
            source(&app, id).name
        ))
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
}

#[test]
fn batch_with_failing_slot_regeneration_rolls_back_the_clone() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    app.song.as_mut().expect("song").arrangement = vec![id, id];
    let before_song = app.song.clone();
    app.undo.clear();
    app.dirty = false;
    let error = execute(
        &mut app,
        OperationRequest::ApplyOps {
            ops: vec![
                slot_regen(1, false, Some(5), false, None, Vec::new()),
                slot_regen(99, false, None, false, None, Vec::new()),
            ],
        },
    )
    .expect_err("second entry fails");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(app.song, before_song, "failed batch rolls back the clone");
    assert!(app.undo.is_empty());
    assert!(!app.dirty);
}

#[test]
fn shared_clone_commit_reports_keep_seed_and_frozen_bass() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    app.song.as_mut().expect("song").arrangement = vec![id, id];
    single_pitch_melody(&mut app, id, 30);
    let operator = source_pattern_mut(&mut app, id);
    operator.steps[3].bass = LaneStep {
        note: LaneNote::Pitch(41),
        tone: None,
        volume: None,
        gate: None,
    };
    app.undo.clear();
    app.dirty = false;
    let output = execute(
        &mut app,
        slot_regen(0, true, None, false, None, vec![FreezeToken::Channel(2)]),
    )
    .expect("shared clone commit");
    let OperationOutput::ArrangementSlotRegenerated {
        keep_seed,
        seed,
        pattern_id,
        cloned,
        candidate: _,
        ..
    } = output
    else {
        panic!("expected a slot commit");
    };
    assert!(cloned);
    assert!(keep_seed);
    let source_seed = source(&app, id).origin.as_ref().expect("origin").seed;
    assert_eq!(seed, source_seed);
    let fresh = source(&app, pattern_id);
    assert_eq!(fresh.origin.as_ref().expect("origin").seed, seed);
    assert_eq!(
        fresh.steps[3].bass.note,
        LaneNote::Pitch(41),
        "frozen bass keeps the source hand edit"
    );
}
