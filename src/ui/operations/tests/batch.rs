//! `apply_ops` batch semantics at the operation seam: one snapshot for a
//! changed batch, none for an unchanged one, and an isolated transaction on
//! failure. The committed live sync lives in [`super::batch_sync`].

use super::super::{
    ConfirmFlags, OperationClass, OperationOutput, OperationRequest, execute_from_api,
};
use super::batch_support::{BatchApp, batch_app, clean_baseline, pattern_name, run, song};
use crate::audio::StepPosition;
use crate::model::step::Lane;
use crate::ui::chat::state::RunState;
use crate::ui::operations::LibraryKind;
use crate::ui::playback::PlaybackKind;
use crate::ui::strip::{StepNote, StepView};

fn applied(result: OperationOutput) -> Vec<OperationOutput> {
    match result {
        OperationOutput::OperationsApplied { results } => results,
        other => panic!("expected a batch result, got {other:?}"),
    }
}

#[test]
fn batch_requests_carry_their_classification_and_name() {
    let request = OperationRequest::ApplyOps { ops: Vec::new() };
    assert_eq!(request.classification(), OperationClass::DocumentMutation);
    assert_eq!(request.name(), "apply_ops");
}

#[test]
fn changed_batch_pushes_one_snapshot_and_returns_every_result() {
    let BatchApp { mut app, id, .. } = batch_app();
    let before = app.song.clone();
    let result = run(
        &mut app,
        vec![
            OperationRequest::RenamePattern {
                pattern_id: id,
                name: "Lead".to_owned(),
            },
            OperationRequest::SetSongMetadata {
                title: Some("Anthem".to_owned()),
                author: None,
                notes: None,
            },
        ],
    )
    .expect("batch runs");
    assert_eq!(result.summary().as_deref(), Some("Applied 2 operations"));
    let results = applied(result);
    assert_eq!(results.len(), 2);
    assert_eq!(
        results[0].summary().as_deref(),
        Some("Renamed pattern \"Lead\"")
    );
    assert_eq!(
        results[1].summary().as_deref(),
        Some("Updated song metadata")
    );

    assert_eq!(app.undo.len(), 1, "exactly one snapshot");
    assert_eq!(app.undo[0], before.expect("song"), "pre-batch song");
    assert!(app.dirty, "one dirty mark");
    assert_eq!(pattern_name(&app, id), "Lead");
    assert_eq!(song(&app).metadata.title, "Anthem");
}

#[test]
fn single_entry_batch_uses_the_singular_summary() {
    let BatchApp { mut app, id, .. } = batch_app();
    let result = run(
        &mut app,
        vec![OperationRequest::RenamePattern {
            pattern_id: id,
            name: "Lead".to_owned(),
        }],
    )
    .expect("batch runs");
    assert_eq!(result.summary().as_deref(), Some("Applied 1 operation"));
    assert_eq!(applied(result).len(), 1);
}

#[test]
fn all_no_op_batch_leaves_the_live_app_untouched() {
    let BatchApp { mut app, id, .. } = batch_app();
    let name = pattern_name(&app, id);
    let before = app.song.clone();
    let result = run(
        &mut app,
        vec![
            OperationRequest::RenamePattern {
                pattern_id: id,
                name,
            },
            OperationRequest::SetSongMetadata {
                title: None,
                author: None,
                notes: None,
            },
        ],
    )
    .expect("batch runs");
    let results = applied(result);
    assert!(matches!(
        results[0],
        OperationOutput::PatternRenamed { changed: false, .. }
    ));
    assert!(app.undo.is_empty(), "no snapshot for an unchanged song");
    assert!(!app.dirty, "dirty flag unchanged");
    assert_eq!(app.song, before);
}

#[test]
fn a_batch_with_only_no_op_play_range_entries_leaves_the_live_app_untouched() {
    let BatchApp { mut app, id, .. } = batch_app();
    {
        let song = app.song.as_mut().expect("song");
        song.arrangement = vec![id, id];
        song.playback.play_start = 0;
        song.playback.play_end = 1;
    }
    clean_baseline(&mut app);
    app.set_status("pending");
    let export_before = Some(crate::ui::export::summary(app.song.as_ref()));
    app.export_summary = export_before.clone();
    let before = app.song.clone();

    let result = run(
        &mut app,
        vec![
            OperationRequest::SetPlayRange {
                play_start: Some(0),
                play_end: Some(1),
            },
            OperationRequest::ResetPlayRange,
        ],
    )
    .expect("batch runs");
    let results = applied(result);
    assert_eq!(results.len(), 2);
    assert!(matches!(
        results[0],
        OperationOutput::PlayRangeUpdated { changed: false, .. }
    ));
    assert!(matches!(
        results[1],
        OperationOutput::PlayRangeUpdated { changed: false, .. }
    ));
    assert!(app.undo.is_empty(), "all-no-op batch takes no snapshot");
    assert!(!app.dirty, "dirty flag untouched");
    assert_eq!(app.song, before, "song untouched");
    assert_eq!(app.status_message(), Some("pending"), "status untouched");
    assert_eq!(
        app.export_summary, export_before,
        "export summary untouched"
    );
}

#[test]
fn a_batch_normalizes_the_play_range_snapshot_carve_out() {
    // Unchanged: both standalone and batch leave the song clean; the batch
    // takes no snapshot.
    let BatchApp { mut app, .. } = batch_app();
    run(
        &mut app,
        vec![OperationRequest::SetPlayRange {
            play_start: Some(2),
            play_end: Some(4),
        }],
    )
    .expect("batch runs");
    assert!(app.undo.is_empty(), "no snapshot on an empty arrangement");
    assert!(!app.dirty, "unchanged batch leaves dirty alone");

    // Changed: the standalone carve-out takes no snapshot; the batch does.
    let id = app.song.as_ref().expect("song").patterns[0].id;
    let document = app.song.as_mut().expect("song");
    document.arrangement = vec![id, id];
    document.playback.play_start = 0;
    document.playback.play_end = 1;
    clean_baseline(&mut app);
    let before = app.song.clone();
    run(
        &mut app,
        vec![OperationRequest::SetPlayRange {
            play_start: None,
            play_end: Some(0),
        }],
    )
    .expect("batch runs");
    assert_eq!(app.undo.len(), 1, "one snapshot despite the carve-out");
    assert_eq!(app.undo[0], before.expect("song"));
    assert!(app.dirty);
    assert_eq!(song(&app).playback.play_end, 0);
}

#[test]
fn batch_without_an_open_song_answers_not_found() {
    let BatchApp { mut app, .. } = batch_app();
    app.song = None;
    let error = run(
        &mut app,
        vec![OperationRequest::SetSongMetadata {
            title: Some("x".to_owned()),
            author: None,
            notes: None,
        }],
    )
    .expect_err("no song");
    assert_eq!(error.code(), "not_found");
}

#[test]
fn inner_failure_leaves_the_live_app_byte_and_view_identical() {
    let BatchApp {
        mut app,
        id,
        position,
        ..
    } = batch_app();
    {
        let song = app.song.as_mut().expect("song");
        song.arrangement = vec![id, id];
        song.playback.play_start = 0;
        song.playback.play_end = 1;
        song.patterns[0].name = "Original".to_owned();
    }
    app.undo.push_back(song(&app).clone());
    app.redo.push(song(&app).clone());
    app.dirty = true;
    app.export_status = Some("pending".to_owned());
    app.export_summary = Some(crate::ui::export::summary(app.song.as_ref()));
    let export_before = app.export_summary.clone();
    app.playing = PlaybackKind::Song;
    position.replace(Some(StepPosition { slot: 0, step: 1 }));
    app.markers.update(Some(&StepView {
        slot: 0,
        step: 0,
        lanes: vec![(Lane::Melody, StepNote::Pitch(40))],
    }));
    let before = app.song.clone();
    let undo_before = app.undo.clone();
    let redo_before = app.redo.clone();

    let error = run(
        &mut app,
        vec![
            // A real edit whose live side effects (transport stop) must not leak.
            OperationRequest::SetPlayRange {
                play_start: None,
                play_end: Some(0),
            },
            OperationRequest::RenamePattern {
                pattern_id: id,
                name: "Lead".to_owned(),
            },
            OperationRequest::DeletePattern {
                pattern_id: id,
                flags: ConfirmFlags::none(),
            },
        ],
    )
    .expect_err("referenced delete needs confirm");

    assert_eq!(error.code(), "confirmation_needed");
    assert_eq!(
        error.message(),
        "op 2 (delete_pattern) failed: pattern \"Lead\" is used by 2 arrangement slot(s)"
    );
    assert_eq!(app.song, before, "song byte-identical");
    assert_eq!(app.undo, undo_before, "undo stack untouched");
    assert_eq!(app.redo, redo_before, "redo stack untouched");
    assert!(app.dirty, "dirty flag untouched");
    assert_eq!(app.export_status.as_deref(), Some("pending"));
    assert_eq!(
        app.export_summary, export_before,
        "export summary untouched"
    );
    assert_eq!(app.playing, PlaybackKind::Song, "transport untouched");
    assert_eq!(*position.borrow(), Some(StepPosition { slot: 0, step: 1 }));
    assert!(app.markers.encodings().contains(&(Lane::Melody, 40)));
    assert_eq!(pattern_name(&app, id), "Original");
}

#[test]
fn inner_validation_failure_names_entry_zero() {
    let BatchApp { mut app, id, .. } = batch_app();
    let before = app.song.clone();
    let error = run(
        &mut app,
        vec![OperationRequest::RenamePattern {
            pattern_id: id,
            name: String::new(),
        }],
    )
    .expect_err("empty name refused");
    assert_eq!(error.code(), "validation_failed");
    assert!(
        error
            .message()
            .starts_with("op 0 (rename_pattern) failed: "),
        "{:?}",
        error.message()
    );
    assert_eq!(app.song, before);
}

#[test]
fn inner_io_failure_names_entry_zero() {
    let BatchApp { mut app, .. } = batch_app();
    let path = crate::storage::template_path(&app.dir, "bad");
    std::fs::create_dir_all(path.parent().expect("templates dir")).expect("dirs");
    std::fs::write(&path, b"not a template").expect("garbage template");
    let before = app.song.clone();
    let error = run(
        &mut app,
        vec![OperationRequest::ApplyTemplate {
            name: "bad".to_owned(),
        }],
    )
    .expect_err("corrupt template is an io error");
    assert_eq!(error.code(), "io_error");
    assert!(
        error
            .message()
            .starts_with("op 0 (apply_template) failed: "),
        "{:?}",
        error.message()
    );
    assert_eq!(app.song, before);
}

#[test]
fn inner_transpose_guard_reads_the_live_transport() {
    let BatchApp {
        mut app,
        id,
        position,
        ..
    } = batch_app();
    position.replace(Some(StepPosition { slot: 0, step: 0 }));
    let before = app.song.clone();
    let error = run(
        &mut app,
        vec![OperationRequest::TransposeStepRange {
            pattern_id: id,
            start_step: 0,
            end_step: 0,
            lanes: vec![Lane::Melody],
            delta: 1,
        }],
    )
    .expect_err("playing transport refuses transpose");
    assert_eq!(error.code(), "forbidden");
    assert_eq!(
        error.message(),
        "op 0 (transpose_step_range) failed: cannot transpose while playing"
    );
    assert_eq!(app.song, before);
    assert_eq!(*position.borrow(), Some(StepPosition { slot: 0, step: 0 }));
}

#[test]
fn preset_creation_inside_a_batch_reads_the_live_generator_form() {
    let BatchApp { mut app, .. } = batch_app();
    let mut form = crate::ui::generator::GeneratorForm::from_generator(&song(&app).generator);
    form.generator.speed = 240;
    app.generator = Some(crate::ui::generator::GeneratorState {
        target: crate::ui::generator::GeneratorTarget::Song,
        form,
        row: 0,
        scroll: 0,
        error: None,
    });
    let count = song(&app).libraries.presets.len();
    run(
        &mut app,
        vec![OperationRequest::AddLibraryItem {
            kind: LibraryKind::Presets,
        }],
    )
    .expect("preset created");
    let presets = &song(&app).libraries.presets;
    assert_eq!(presets.len(), count + 1);
    assert_eq!(
        presets.last().expect("new preset").speed,
        240,
        "the live open form supplied the preset fields"
    );
}

#[test]
fn outer_batch_records_exactly_one_chat_history_summary() {
    let BatchApp { mut app, id, .. } = batch_app();
    app.filename = Some("BatchSong".to_owned());
    app.chat.bound_filename = app.filename.clone();
    app.chat.run = RunState::Running {
        started_at: std::time::Instant::now(),
    };
    let before = app.chat.history.len();
    execute_from_api(
        &mut app,
        OperationRequest::ApplyOps {
            ops: vec![
                OperationRequest::RenamePattern {
                    pattern_id: id,
                    name: "Lead".to_owned(),
                },
                OperationRequest::SetSongMetadata {
                    title: Some("Anthem".to_owned()),
                    author: None,
                    notes: None,
                },
            ],
        },
    )
    .expect("batch runs");
    assert_eq!(app.chat.history.len(), before + 1, "one outer summary");
    assert_eq!(app.chat.history[before].text, "Applied 2 operations");
}
