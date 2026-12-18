//! The `generate_song` stored-block path: absent `generator` resolves at
//! execution to the open song's stored generator block, validates and
//! confirms exactly like an explicit block, and commits nothing new.

use super::super::{ConfirmFlags, OperationError, OperationOutput, OperationRequest, execute};
use super::batch_support::{BatchApp, batch_app, run, song};
use super::generator_tests::empty_pool_app;
use crate::generator::generate_song;
use crate::ui::operations::{GeneratorUpdateFields, OperationRequest as Req};

fn generate(
    app_g: Option<crate::model::song::SongGenerator>,
    flags: ConfirmFlags,
) -> OperationRequest {
    OperationRequest::GenerateSong {
        generator: app_g,
        flags,
    }
}

#[test]
fn absent_generator_generates_from_the_stored_block_like_sending_it_explicitly() {
    let (_directory, mut app) = empty_pool_app();
    app.song.as_mut().expect("song").generator.seed = 42;
    let stored = app.song.as_ref().expect("song").generator.clone();
    let library = app.song.as_ref().expect("song").libraries.clone();
    let expected = generate_song(&stored, &library).expect("pure generation");

    // The absent path over a fresh pool needs no confirm and succeeds.
    let absent =
        execute(&mut app, generate(None, ConfirmFlags::none())).expect("stored-block generation");
    let explicit = {
        let (_directory, mut second) = empty_pool_app();
        second.song.as_mut().expect("song").generator.seed = 42;
        let stored = second.song.as_ref().expect("song").generator.clone();
        execute(&mut second, generate(Some(stored), ConfirmFlags::none()))
            .expect("explicit generation")
    };
    assert_eq!(absent, explicit, "same result shape both modes");
    let OperationOutput::SongGenerated { patterns, bars, .. } = absent else {
        panic!("expected generated song");
    };
    let song = app.song.as_ref().expect("song");
    assert_eq!(song.patterns, expected.patterns);
    assert_eq!(song.arrangement, expected.arrangement);
    assert_eq!(patterns, expected.patterns.len());
    assert_eq!(bars, stored.bars);
    // The stored block commits nothing new: the song defaults are the
    // block the generation read, byte-identical.
    assert_eq!(song.generator, stored);
}

#[test]
fn absent_generator_validates_the_stored_block_before_anything_changes() {
    let (_directory, mut app) = empty_pool_app();
    app.new_empty_pattern();
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    app.song.as_mut().expect("song").generator.speed = 100;
    let before = app.song.clone();

    let error = execute(&mut app, generate(None, ConfirmFlags::confirmed()))
        .expect_err("an invalid stored block refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(
        error.to_string().contains("speed must be one of"),
        "same validation an explicit block gets: {error}"
    );
    assert_eq!(app.song, before, "nothing changed");
    assert!(app.undo.is_empty() && !app.dirty);
}

#[test]
fn generator_validation_precedes_the_confirm_rule_in_both_modes() {
    let (_directory, mut app) = empty_pool_app();
    app.new_empty_pattern();
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    app.song.as_mut().expect("song").generator.speed = 100;

    // Stored mode: an invalid block is validation_failed even though the
    // confirm flag is also missing over the non-empty pool.
    let error = execute(&mut app, generate(None, ConfirmFlags::none()))
        .expect_err("validation precedes confirm");
    assert_eq!(error.code(), "validation_failed");

    // Explicit mode keeps the same order.
    let invalid = app.song.as_ref().expect("song").generator.clone();
    let error = execute(&mut app, generate(Some(invalid), ConfirmFlags::none()))
        .expect_err("validation precedes confirm");
    assert_eq!(error.code(), "validation_failed");

    // A valid stored block still needs the confirm flag over the pool.
    app.song.as_mut().expect("song").generator.speed = 216;
    let error = execute(&mut app, generate(None, ConfirmFlags::none()))
        .expect_err("pool replacement needs confirm");
    assert_eq!(error.code(), "confirmation_needed");
    assert!(app.undo.is_empty() && !app.dirty);
}

#[test]
fn a_fresh_song_generates_from_its_default_stored_block() {
    let (_directory, mut app) = empty_pool_app();
    let output =
        execute(&mut app, generate(None, ConfirmFlags::none())).expect("fresh song generates");
    let OperationOutput::SongGenerated { patterns, .. } = output else {
        panic!("expected generated song");
    };
    assert_eq!(patterns, app.song.as_ref().expect("song").patterns.len());
    assert!(patterns >= 1);
    assert!(!app.song.as_ref().expect("song").arrangement.is_empty());
}

#[test]
fn a_failed_generation_commits_no_block_in_either_mode() {
    let (_directory, mut app) = empty_pool_app();
    app.new_empty_pattern();
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    let before = app.song.as_ref().expect("song").generator.clone();

    // Explicit: the out-of-range block is never committed as the defaults.
    let mut invalid = before.clone();
    invalid.melo_density = 7;
    let error = execute(&mut app, generate(Some(invalid), ConfirmFlags::confirmed()))
        .expect_err("invalid density refuses");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(
        app.song.as_ref().expect("song").generator,
        before,
        "no block commit on failure"
    );

    // Stored: the block is already stored, so the generation itself fails.
    app.song.as_mut().expect("song").generator.melo_density = 7;
    let error = execute(&mut app, generate(None, ConfirmFlags::confirmed()))
        .expect_err("invalid stored block refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(app.undo.is_empty() && !app.dirty);
}

#[test]
fn a_batch_configures_then_generates_from_the_entry_stored_block() {
    let BatchApp { mut app, .. } = batch_app();
    let stored = song(&app).generator.clone();
    run(
        &mut app,
        vec![
            Req::UpdateGenerator {
                fields: GeneratorUpdateFields {
                    seed: Some(42),
                    ..GeneratorUpdateFields::default()
                },
            },
            Req::GenerateSong {
                generator: None,
                flags: ConfirmFlags::confirmed(),
            },
        ],
    )
    .expect("configure-then-generate batch");
    let library = song(&app).libraries.clone();
    let mut configured = stored.clone();
    configured.seed = 42;
    let expected = generate_song(&configured, &library).expect("pure generation");
    assert_eq!(song(&app).patterns, expected.patterns);
    assert_eq!(song(&app).generator.seed, 42, "the entry-stored block");
    assert_eq!(app.undo.len(), 1, "one batch snapshot");
    assert!(app.dirty);
}

#[test]
fn a_failing_later_entry_rolls_the_configure_generate_batch_back() {
    let BatchApp { mut app, id, .. } = batch_app();
    let before = app.song.clone();
    let response = run(
        &mut app,
        vec![
            Req::UpdateGenerator {
                fields: GeneratorUpdateFields {
                    seed: Some(42),
                    ..GeneratorUpdateFields::default()
                },
            },
            Req::GenerateSong {
                generator: None,
                flags: ConfirmFlags::confirmed(),
            },
            Req::RenamePattern {
                pattern_id: id + 999,
                name: "Lead".to_owned(),
            },
        ],
    );
    let error = response.expect_err("the dangling rename fails");
    assert_eq!(error.code(), "not_found", "{error}");
    assert!(error.to_string().contains("op 2 (rename_pattern)"));
    assert_eq!(app.song, before, "the whole batch rolled back");
    assert!(app.undo.is_empty() && !app.dirty);
}

#[test]
fn update_generator_op_alias_matches_the_request_shape() {
    // Keeps the local import honest: the batch entries above are the
    // same request type `execute` dispatches.
    let request: OperationRequest = Req::UpdateGenerator {
        fields: GeneratorUpdateFields::default(),
    };
    assert_eq!(request.name(), "update_generator");
    let _ = OperationError::ValidationFailed {
        message: String::new(),
    };
}
