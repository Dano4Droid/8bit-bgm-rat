//! Generator operations (ticket 06) at the operation seam: song and
//! pattern generation parity with the pure generator, regenerate and
//! rebuild parity, and the transpose carve-out.

use super::app_with_pattern;
use crate::generator::{
    Timing, generate_pattern, generate_song, next_seed, rebuild_accompaniment, regenerate_pattern,
};
use crate::model::ids::PatternId;
use crate::model::note::LaneNote;
use crate::model::song::GeneratorParams;
use crate::ui::App;
use crate::ui::operations::{ConfirmFlags, OperationOutput, OperationRequest, execute};
use crate::ui::test_support::RecordingAudio;

pub(super) fn empty_pool_app() -> (tempfile::TempDir, App) {
    let directory = tempfile::tempdir().expect("temp dir");
    let (audio, _log) = RecordingAudio::new();
    let mut app = App::new(Box::new(audio), directory.path());
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    (directory, app)
}

pub(super) fn generated_app() -> (tempfile::TempDir, App, Vec<PatternId>) {
    let (_directory, mut app) = empty_pool_app();
    // Pin the seed: App::new draws it from rand (fresh_song), and some seeds
    // generate a first bar with no pitched melody, which rebuild rightly
    // refuses with NoMelody. A fixed seed keeps the fixture deterministic.
    app.song.as_mut().expect("song").generator.seed = 42;
    let generator = app.song.as_ref().expect("song").generator.clone();
    execute(
        &mut app,
        OperationRequest::GenerateSong {
            generator: Some(generator),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("generate song");
    app.undo.clear();
    app.dirty = false;
    let ids = app
        .song
        .as_ref()
        .expect("song")
        .patterns
        .iter()
        .map(|pattern| pattern.id)
        .collect();
    (_directory, app, ids)
}

#[test]
fn generate_song_matches_the_pure_generator_and_needs_confirm_over_a_pool() {
    let (_directory, mut app, _id) = app_with_pattern();
    let generator = app.song.as_ref().expect("song").generator.clone();
    let library = app.song.as_ref().expect("song").libraries.clone();
    let expected = generate_song(&generator, &library).expect("direct generation");

    let error = execute(
        &mut app,
        OperationRequest::GenerateSong {
            generator: Some(generator.clone()),
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("pool replacement needs confirm");
    assert_eq!(error.code(), "confirmation_needed");
    assert!(app.undo.is_empty() && !app.dirty);

    let output = execute(
        &mut app,
        OperationRequest::GenerateSong {
            generator: Some(generator),
            flags: ConfirmFlags::confirmed(),
        },
    )
    .expect("confirmed generation");
    assert_eq!(output.summary().as_deref(), Some("Generated song"));
    let song = app.song.as_ref().expect("song");
    assert_eq!(song.patterns, expected.patterns);
    assert_eq!(song.arrangement, expected.arrangement);
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
}

#[test]
fn generate_pattern_matches_the_pure_generator() {
    let (_directory, mut app, ids) = generated_app();
    let song = app.song.as_ref().expect("song");
    let generator = song.generator.clone();
    let params = GeneratorParams::from(&generator);
    let timing = Timing::from(&generator);
    let expected = generate_pattern(
        &song
            .libraries
            .chord(generator.chord)
            .expect("chord")
            .clone(),
        0,
        &params,
        &song.libraries.clone(),
        params.layout,
        42,
        timing,
        timing,
        &format!("Pattern {}", song.patterns.len() + 1),
    )
    .expect("direct one-bar generation");
    let pool_before = app.song.as_ref().expect("song").patterns.len();

    let output = execute(
        &mut app,
        OperationRequest::GeneratePattern {
            seed: 42,
            pattern_chord: generator.chord,
            pattern_entry: 0,
            params,
            timing,
            pool_index: None,
            arrangement_slot: None,
        },
    )
    .expect("generate pattern");
    let OperationOutput::PatternGenerated { pattern_id, .. } = output else {
        panic!("expected generated pattern");
    };
    let song = app.song.as_ref().expect("song");
    assert_eq!(song.patterns.len(), pool_before + 1);
    let fresh = song.pattern(pattern_id).expect("new pattern");
    assert_eq!(fresh.chord_spans, expected.chord_spans);
    assert_eq!(fresh.steps, expected.steps);
    assert_eq!(fresh.origin, expected.origin);
    assert!(ids.contains(&pattern_id) == false);
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
}

#[test]
fn regenerate_and_rebuild_match_the_pure_generator() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let (pattern_before, library, chord, defaults, generator_seed) = {
        let song = app.song.as_ref().expect("song");
        (
            song.pattern(id).expect("pattern").clone(),
            song.libraries.clone(),
            song.libraries
                .chord(song.generator.chord)
                .expect("chord")
                .clone(),
            Timing::from(&song.generator),
            song.generator.seed,
        )
    };
    let params = pattern_before
        .origin
        .as_ref()
        .expect("origin")
        .params
        .clone();
    let expected_rebuild = rebuild_accompaniment(
        &pattern_before,
        &params,
        &library,
        &chord,
        pattern_before
            .origin
            .as_ref()
            .expect("origin")
            .seed
            .wrapping_add(1),
        defaults,
    )
    .expect("direct rebuild");

    execute(
        &mut app,
        OperationRequest::RebuildPattern { pattern_id: id },
    )
    .expect("rebuild through operation");
    assert_eq!(
        app.song.as_ref().expect("song").pattern(id),
        Some(&expected_rebuild)
    );
    assert_eq!(app.undo.len(), 1);

    // Rebuild changed the pattern; regenerate from the rebuilt state.
    let (pattern_now, params_now) = {
        let pattern = app
            .song
            .as_ref()
            .expect("song")
            .pattern(id)
            .expect("pattern")
            .clone();
        let params = pattern.origin.as_ref().expect("origin").params.clone();
        (pattern, params)
    };
    let expected_regen = regenerate_pattern(
        &pattern_now,
        &params_now,
        &app.song.as_ref().expect("song").libraries.clone(),
        &chord,
        next_seed(&pattern_now, false, generator_seed),
        defaults,
    )
    .expect("direct regenerate after rebuild");
    execute(
        &mut app,
        OperationRequest::RegeneratePattern {
            pattern_id: id,
            keep_seed: false,
            seed: None,
            dry_run: false,
            overrides: None,
            freeze: Vec::new(),
        },
    )
    .expect("regenerate through operation");
    assert_eq!(
        app.song.as_ref().expect("song").pattern(id),
        Some(&expected_regen)
    );
    assert_eq!(app.undo.len(), 2);
}

#[test]
fn commit_transpose_carveout_shifts_without_a_snapshot_and_refuses_atomically() {
    let (_directory, mut app, id) = app_with_pattern();
    {
        let song = app.song.as_mut().expect("song");
        song.patterns[0].steps[0].melody.note = LaneNote::Pitch(36);
    }
    app.undo.clear();
    app.dirty = false;

    let output = execute(
        &mut app,
        OperationRequest::CommitTranspose {
            transpose: 2,
            keep_notes: true,
            pattern_id: Some(id),
        },
    )
    .expect("transpose pattern");
    assert_eq!(output.summary().as_deref(), Some("Set transpose to +2"));
    let song = app.song.as_ref().expect("song");
    assert_eq!(song.generator.transpose, 2);
    assert_eq!(song.patterns[0].steps[0].melody.note, LaneNote::Pitch(38));
    assert!(app.undo.is_empty(), "transpose takes no snapshot");
    assert!(app.dirty);

    // A pitch at the top refuses the whole commit atomically.
    app.dirty = false;
    app.song.as_mut().expect("song").patterns[0].steps[0]
        .melody
        .note = LaneNote::Pitch(59);
    let error = execute(
        &mut app,
        OperationRequest::CommitTranspose {
            transpose: 5,
            keep_notes: true,
            pattern_id: Some(id),
        },
    )
    .expect_err("out-of-range transpose refuses");
    assert_eq!(error.code(), "validation_failed");
    let song = app.song.as_ref().expect("song");
    assert_eq!(song.generator.transpose, 2);
    assert_eq!(song.patterns[0].steps[0].melody.note, LaneNote::Pitch(59));
    assert!(app.undo.is_empty());
    assert!(!app.dirty);

    // keep_notes false is a document no-op, exactly like the staged form.
    let noop = execute(
        &mut app,
        OperationRequest::CommitTranspose {
            transpose: 4,
            keep_notes: false,
            pattern_id: None,
        },
    )
    .expect("keep-notes-off transpose");
    assert!(matches!(
        noop,
        OperationOutput::TransposeCommitted { changed: false, .. }
    ));
    assert_eq!(app.song.as_ref().expect("song").generator.transpose, 2);
}

#[test]
fn new_requests_carry_their_classification_and_name() {
    assert_eq!(
        OperationRequest::GetLibrary.classification(),
        crate::ui::operations::OperationClass::Read
    );
    assert_eq!(OperationRequest::GetLibrary.name(), "get_library");
    assert_eq!(
        OperationRequest::ResetLibrary.classification(),
        crate::ui::operations::OperationClass::DocumentMutation
    );
    assert_eq!(OperationRequest::ResetLibrary.name(), "reset_library");
    assert_eq!(
        OperationRequest::CommitTranspose {
            transpose: 1,
            keep_notes: true,
            pattern_id: None,
        }
        .name(),
        "commit_transpose"
    );
}

#[test]
fn generate_song_refuses_out_of_range_generator_fields() {
    let (_directory, mut app) = empty_pool_app();
    let mut generator = app.song.as_ref().expect("song").generator.clone();
    generator.speed = 100;
    let error = execute(
        &mut app,
        OperationRequest::GenerateSong {
            generator: Some(generator),
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("illegal tempo refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(app.undo.is_empty() && !app.dirty);
}
