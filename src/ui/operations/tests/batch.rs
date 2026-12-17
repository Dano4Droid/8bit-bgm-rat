//! `apply_ops` batch semantics at the operation seam: one snapshot for a
//! changed batch, none for an unchanged one, an isolated transaction on
//! failure, and the consolidated live commit sync.

use tempfile::TempDir;

use super::super::{
    ConfirmFlags, OperationClass, OperationError, OperationOutput, OperationRequest, execute,
};
use crate::audio::StepPosition;
use crate::model::ids::PatternId;
use crate::model::song::Song;
use crate::model::step::Lane;
use crate::model::template::Template;
use crate::ui::App;
use crate::ui::chat::state::RunState;
use crate::ui::library::Page;
use crate::ui::operations::LibraryKind;
use crate::ui::playback::PlaybackKind;
use crate::ui::song::SongPane;
use crate::ui::strip::{StepNote, StepView};
use crate::ui::test_support::{Call, CallLog, PositionHandle, RecordingAudio};

struct BatchApp {
    _directory: TempDir,
    app: App,
    id: PatternId,
    log: CallLog,
    position: PositionHandle,
}

fn batch_app() -> BatchApp {
    let directory = tempfile::tempdir().expect("temp dir");
    let (audio, log) = RecordingAudio::new();
    let position = audio.position_handle();
    let mut app = App::new(Box::new(audio), directory.path());
    app.new_empty_pattern();
    let id = app
        .song
        .as_ref()
        .and_then(|song| song.patterns.first())
        .expect("one pattern")
        .id;
    clean_baseline(&mut app);
    BatchApp {
        _directory: directory,
        app,
        id,
        log,
        position,
    }
}

/// Replace the song with a full generator run and reset the bookkeeping.
fn generated(app: &mut App) {
    let song = app.song.as_ref().expect("song").clone();
    let generated =
        crate::generator::generate_song(&song.generator, &song.libraries).expect("generates");
    let speed = generated.timing.speed;
    app.apply_generated_song(generated.patterns, generated.arrangement, speed);
    clean_baseline(app);
}

fn clean_baseline(app: &mut App) {
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    app.export_summary = None;
    app.pool_selection = None;
    app.arrangement_selection = 0;
    app.song_pool_scroll = 0;
    app.song_arrangement_scroll = 0;
    app.markers.clear();
}

fn run(app: &mut App, ops: Vec<OperationRequest>) -> Result<OperationOutput, OperationError> {
    execute(app, OperationRequest::ApplyOps { ops })
}

fn applied(result: OperationOutput) -> Vec<OperationOutput> {
    match result {
        OperationOutput::OperationsApplied { results } => results,
        other => panic!("expected a batch result, got {other:?}"),
    }
}

fn song(app: &App) -> &Song {
    app.song.as_ref().expect("open song")
}

fn pattern_name(app: &App, id: PatternId) -> String {
    song(app).pattern(id).expect("pattern").name.clone()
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
fn a_batch_normalizes_the_play_range_snapshot_carve_out() {
    // Unchanged: the standalone carve-out marks dirty; the batch does not.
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
    app.undo.push(song(&app).clone());
    app.redo.push(song(&app).clone());
    app.dirty = true;
    app.export_status = Some("pending".to_owned());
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
    assert_eq!(app.playing, PlaybackKind::Song, "transport untouched");
    assert_eq!(*position.borrow(), Some(StepPosition { slot: 0, step: 1 }));
    assert_eq!(app.markers.note(Lane::Melody), Some(40));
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
    form.speed = 240;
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
fn changed_batch_syncs_live_audio_stops_playback_and_clears_markers() {
    let BatchApp {
        mut app,
        id,
        log,
        position,
        ..
    } = batch_app();
    app.song.as_mut().expect("song").arrangement = vec![id];
    app.playing = PlaybackKind::Song;
    position.replace(Some(StepPosition { slot: 0, step: 0 }));
    app.markers.update(Some(&StepView {
        slot: 0,
        step: 0,
        lanes: vec![(Lane::Bass, StepNote::Pitch(36))],
    }));
    let seen = log.borrow().len();
    run(
        &mut app,
        vec![OperationRequest::RenamePattern {
            pattern_id: id,
            name: "Lead".to_owned(),
        }],
    )
    .expect("batch runs");

    let calls: Vec<Call> = log.borrow()[seen..].to_vec();
    assert!(
        calls.iter().any(|call| matches!(call, Call::Library(_))),
        "audio library refreshed: {calls:?}"
    );
    assert!(
        calls.iter().any(|call| matches!(call, Call::SetLooped(_))),
        "looping flag refreshed: {calls:?}"
    );
    assert!(
        calls.iter().any(|call| matches!(call, Call::Stop)),
        "transport stopped: {calls:?}"
    );
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert_eq!(app.markers.note(Lane::Bass), None);
}

#[test]
fn play_range_and_regeneration_changes_stop_the_song_transport() {
    let BatchApp {
        mut app,
        id,
        log,
        position,
        ..
    } = batch_app();
    {
        let document = app.song.as_mut().expect("song");
        document.arrangement = vec![id, id];
        document.playback.play_start = 0;
        document.playback.play_end = 1;
    }
    app.playing = PlaybackKind::Song;
    position.replace(Some(StepPosition { slot: 0, step: 0 }));
    let seen = log.borrow().len();
    run(
        &mut app,
        vec![OperationRequest::SetPlayRange {
            play_start: None,
            play_end: Some(0),
        }],
    )
    .expect("batch runs");
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(
        log.borrow()[seen..]
            .iter()
            .any(|call| matches!(call, Call::Stop)),
        "a changed play range stops the transport"
    );
}

#[test]
fn batch_generation_resets_pool_selection_and_song_scrolls() {
    let BatchApp { mut app, .. } = batch_app();
    generated(&mut app);
    let mut generator = song(&app).generator.clone();
    generator.seed ^= 0x9E37_79B9_7F4A_7C15;
    app.pool_selection = None;
    app.arrangement_selection = 3;
    app.song_pool_scroll = 4;
    app.song_arrangement_scroll = 5;
    run(
        &mut app,
        vec![OperationRequest::GenerateSong {
            generator,
            flags: ConfirmFlags::confirmed(),
        }],
    )
    .expect("generation batch runs");
    let first = song(&app).patterns.first().map(|pattern| pattern.id);
    assert_eq!(app.pool_selection, first);
    assert_eq!(app.arrangement_selection, 0);
    assert_eq!(app.song_pool_scroll, 0);
    assert_eq!(app.song_arrangement_scroll, 0);
    assert_eq!(app.undo.len(), 1);
}

#[test]
fn regeneration_inside_a_batch_refreshes_the_open_tracker_lanes() {
    let BatchApp { mut app, .. } = batch_app();
    generated(&mut app);
    let id = song(&app).patterns[0].id;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(id);
    app.open_tracker_for_selection();
    assert!(app.tracker.is_some(), "tracker opens");
    app.tracker.as_mut().expect("tracker").lanes = vec![Lane::Melody];
    clean_baseline(&mut app);
    run(
        &mut app,
        vec![
            OperationRequest::RegeneratePattern {
                pattern_id: id,
                keep_seed: false,
                overrides: None,
            },
            OperationRequest::RenamePattern {
                pattern_id: id,
                name: "Regenerated".to_owned(),
            },
        ],
    )
    .expect("batch runs");
    assert!(
        app.tracker.as_ref().expect("tracker").lanes.len() > 1,
        "the displayed lanes were rebuilt"
    );
}

#[test]
fn layout_update_inside_a_batch_refreshes_the_trackers_displayed_lanes() {
    let BatchApp { mut app, .. } = batch_app();
    generated(&mut app);
    let id = song(&app).patterns[0].id;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(id);
    app.open_tracker_for_selection();
    app.tracker.as_mut().expect("tracker").lanes = vec![Lane::Melody];
    let current = song(&app).pattern(id).expect("pattern").layout;
    let layout = crate::model::layout::Layout::ALL
        .iter()
        .copied()
        .find(|candidate| Some(*candidate) != current)
        .expect("another legal layout");
    clean_baseline(&mut app);
    run(
        &mut app,
        vec![OperationRequest::SetPatternLayout {
            pattern_id: id,
            layout: Some(layout),
        }],
    )
    .expect("batch runs");
    assert!(app.tracker.as_ref().expect("tracker").lanes.len() > 1);
}

#[test]
fn pattern_deletion_inside_a_batch_repairs_the_selections() {
    let BatchApp { mut app, id, .. } = batch_app();
    execute(&mut app, OperationRequest::NewPattern { name: None }).expect("second pattern");
    let second = song(&app).patterns[1].id;
    app.song.as_mut().expect("song").arrangement = vec![id];
    clean_baseline(&mut app);
    app.pool_selection = Some(id);
    app.arrangement_selection = 4;
    run(
        &mut app,
        vec![OperationRequest::DeletePattern {
            pattern_id: id,
            flags: ConfirmFlags::confirmed(),
        }],
    )
    .expect("batch runs");
    assert_eq!(app.pool_selection, Some(second));
    assert_eq!(app.arrangement_selection, 0);
}

#[test]
fn library_deletion_inside_a_batch_clamps_the_library_cursor() {
    let BatchApp { mut app, .. } = batch_app();
    let added = execute(
        &mut app,
        OperationRequest::AddLibraryItem {
            kind: LibraryKind::Tones,
        },
    )
    .expect("tone added");
    let OperationOutput::LibraryItemAdded { id, .. } = added else {
        panic!("expected an added tone");
    };
    let page = LibraryKind::Tones.page();
    app.library.page = page;
    let len = page.len(app.library());
    app.library.item = len - 1;
    clean_baseline(&mut app);
    run(
        &mut app,
        vec![OperationRequest::DeleteLibraryItem {
            kind: LibraryKind::Tones,
            id,
        }],
    )
    .expect("batch runs");
    assert_eq!(app.library.item, page.len(app.library()) - 1);
}

#[test]
fn template_apply_inside_a_batch_stops_the_live_library_preview() {
    let BatchApp { mut app, .. } = batch_app();
    let mut libraries = song(&app).libraries.clone();
    let sustain = libraries.tones[0].sustain;
    libraries.tones[0].sustain = if sustain < 100 {
        sustain + 1
    } else {
        sustain - 1
    };
    let path = crate::storage::template_path(&app.dir, "Kit");
    std::fs::create_dir_all(path.parent().expect("templates dir")).expect("dirs");
    crate::storage::save_template(&path, &Template::new(libraries)).expect("template saved");

    app.preview = Some(crate::ui::library::PreviewState {
        page: Page::Drums,
        item: 0,
        row: 0,
        pattern: song(&app).patterns[0].clone(),
    });
    app.playing = PlaybackKind::Preview;
    run(
        &mut app,
        vec![OperationRequest::ApplyTemplate {
            name: "Kit".to_owned(),
        }],
    )
    .expect("batch applies the template");
    assert!(app.preview.is_none(), "the preview stopped");
    assert_eq!(app.playing, PlaybackKind::Stopped);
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
    super::super::execute_from_api(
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
