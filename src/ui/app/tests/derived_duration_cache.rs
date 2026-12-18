//! Revision-keyed derived cache for the shared play-range duration: compile
//! budget at the status line and `get_song_duration` read seam, invalidation
//! coverage for every committed song change, and runtime-only non-bumps.

use ratatui::crossterm::event::KeyModifiers;
use tempfile::TempDir;

use super::{app, app_with_position, press_with};
use crate::model::ids::PatternId;
use crate::model::step::Meter;
use crate::ui::App;
use crate::ui::operations::song_duration::{SongDurationFacts, format_transport, measure};
use crate::ui::operations::{
    ConfirmFlags, LibraryKind as OpLibraryKind, OperationOutput, OperationRequest, execute,
    execute_from_api,
};
use crate::ui::test_support::{PositionHandle, full_song_compiles, reset_full_song_compiles};

fn duration_app() -> (TempDir, App, PatternId) {
    let (directory, mut app, _log) = app();
    finish_duration_fixture(&mut app);
    let id = app.selected_pool().expect("one pattern");
    (directory, app, id)
}

fn duration_app_with_position() -> (TempDir, App, PatternId, PositionHandle) {
    let (directory, mut app, _log, position) = app_with_position();
    finish_duration_fixture(&mut app);
    let id = app.selected_pool().expect("one pattern");
    (directory, app, id, position)
}

fn finish_duration_fixture(app: &mut App) {
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().expect("one pattern");
    let song = app.song.as_mut().expect("open song");
    song.generator.speed = 240;
    song.generator.step = 16;
    song.generator.meter = Meter { num: 4, den: 4 };
    song.arrangement = vec![id];
    song.playback.play_start = 0;
    song.playback.play_end = 0;
    song.playback.looping = true;
    app.mark_edited();
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    reset_full_song_compiles();
}

fn duration_facts(app: &mut App) -> SongDurationFacts {
    let output = execute(app, OperationRequest::GetSongDuration).expect("duration read");
    let OperationOutput::SongDuration(facts) = output else {
        panic!("expected duration facts, got {output:?}");
    };
    facts
}

fn discard_flags() -> ConfirmFlags {
    ConfirmFlags {
        discard: true,
        overwrite: false,
        confirm: false,
    }
}

/// Warm the cache, then assert the next read compiles exactly once, equals
/// the fresh pure measurement, and repeated status/read calls add no compile.
fn assert_refreshed(app: &mut App) -> SongDurationFacts {
    reset_full_song_compiles();
    let cached = duration_facts(app);
    assert_eq!(
        full_song_compiles(),
        1,
        "one compile for the refreshed revision"
    );
    let fresh = measure(app.song().expect("open song")).expect("fresh measurement");
    assert_eq!(cached, fresh, "cached facts equal fresh calculation");
    reset_full_song_compiles();
    let status = app.status_text();
    assert_eq!(full_song_compiles(), 0, "status reuses the cache");
    assert!(
        status.contains(&format_transport(fresh.estimated_seconds)),
        "status shows the cached figure: {status}"
    );
    let output = execute(app, OperationRequest::GetSongDuration).expect("duration read");
    assert_eq!(full_song_compiles(), 0, "repeated read reuses the cache");
    assert_eq!(output, OperationOutput::SongDuration(fresh));
    cached
}

fn assert_bump_refreshes(app: &mut App, edit: impl FnOnce(&mut App)) -> SongDurationFacts {
    let revision = app.document_revision();
    edit(app);
    assert!(
        app.document_revision() > revision,
        "committed change bumps revision"
    );
    assert_refreshed(app)
}

#[test]
fn repeated_frames_status_and_reads_add_at_most_one_compile() {
    let (_directory, mut app, _id) = duration_app();
    reset_full_song_compiles();

    for _ in 0..3 {
        let _ = app.status_text();
    }
    assert_eq!(
        full_song_compiles(),
        1,
        "repeated status renders compile once"
    );

    let first = duration_facts(&mut app);
    let second = duration_facts(&mut app);
    assert_eq!(full_song_compiles(), 1, "repeated API reads add no compile");
    assert_eq!(first, second);
    assert_eq!(first.estimated_seconds, 2.0);

    let fresh = measure(app.song().expect("song")).expect("fresh");
    assert_eq!(first, fresh, "cached results match fresh calculation");
    let _ = app.status_text();
    assert_eq!(
        full_song_compiles(),
        2,
        "only the fresh comparison compiled"
    );
}

#[test]
fn invalid_play_range_adds_no_compile_and_caches_failure() {
    let (_directory, mut app, _id) = duration_app();
    let song = app.song.as_mut().expect("song");
    song.playback.play_end = 7;
    app.mark_edited();
    reset_full_song_compiles();

    let error =
        execute(&mut app, OperationRequest::GetSongDuration).expect_err("invalid range refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(error.message().contains("play range"), "{error:?}");
    assert_eq!(
        full_song_compiles(),
        0,
        "range validation fails before compile"
    );

    let status = app.status_text();
    assert!(
        !status.contains('~'),
        "omits unmeasurable duration: {status}"
    );
    assert_eq!(full_song_compiles(), 0);
    let second = execute(&mut app, OperationRequest::GetSongDuration).expect_err("still refuses");
    assert_eq!(full_song_compiles(), 0);
    assert_eq!(second.message(), error.message());

    let fresh = measure(app.song().expect("song")).expect_err("fresh refuses");
    assert_eq!(error.message(), fresh, "cached failure equals fresh reason");
}

#[test]
fn compile_failure_is_cached_for_status_and_api_reads() {
    let (_directory, mut app, _id) = duration_app();
    app.song
        .as_mut()
        .expect("song")
        .arrangement
        .clone_from(&vec![999]);
    app.mark_edited();
    reset_full_song_compiles();

    let status = app.status_text();
    assert!(
        !status.contains('~'),
        "compile failure omits figure: {status}"
    );
    assert_eq!(full_song_compiles(), 1, "first measurement compiles once");

    let error =
        execute(&mut app, OperationRequest::GetSongDuration).expect_err("compile failure refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(error.message().contains("999"), "{error:?}");
    assert_eq!(full_song_compiles(), 1, "API read reuses cached failure");

    let _ = app.status_text();
    let second = execute(&mut app, OperationRequest::GetSongDuration)
        .expect_err("compile failure still refuses");
    assert_eq!(
        full_song_compiles(),
        1,
        "repeated frames and reads add no compile"
    );
    assert_eq!(second.message(), error.message());
    let fresh = measure(app.song().expect("song")).expect_err("fresh fails");
    assert_eq!(error.message(), fresh, "cached failure equals fresh reason");
}

#[test]
fn metadata_pattern_and_arrangement_edits_bump_and_refresh() {
    let (_directory, mut app, id) = duration_app();
    let _ = duration_facts(&mut app);

    assert_bump_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::SetSongMetadata {
                title: Some("Title".to_owned()),
                author: None,
                notes: None,
            },
        )
        .expect("metadata edit");
    });
    assert_bump_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::RenamePattern {
                pattern_id: id,
                name: "Lead".to_owned(),
            },
        )
        .expect("pattern edit");
    });
    let facts = assert_bump_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::InsertArrangementReference {
                pattern_id: id,
                slot: 1,
            },
        )
        .expect("arrangement edit");
    });
    assert_eq!(facts.estimated_seconds, 4.0, "two slots after insert");
}

#[test]
fn generator_and_library_edits_bump_and_refresh() {
    let (_directory, mut app, _id) = duration_app();
    let _ = duration_facts(&mut app);

    assert_bump_refreshes(&mut app, |app| {
        execute(app, OperationRequest::CycleSongBpm { delta: 1 }).expect("tempo edit");
    });
    let tone_id = app.song().expect("song").libraries.tones[0].id;
    assert_bump_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::RenameLibraryItem {
                kind: OpLibraryKind::Tones,
                id: tone_id,
                name: "Renamed tone".to_owned(),
            },
        )
        .expect("library edit");
    });
}

#[test]
fn play_range_and_looping_edits_bump_and_refresh() {
    let (_directory, mut app, id) = duration_app();
    execute(
        &mut app,
        OperationRequest::InsertArrangementReference {
            pattern_id: id,
            slot: 1,
        },
    )
    .expect("two-slot arrangement");
    let _ = duration_facts(&mut app);

    let facts = assert_bump_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::SetPlayRange {
                play_start: None,
                play_end: Some(0),
            },
        )
        .expect("range edit");
    });
    assert_eq!(facts.estimated_seconds, 2.0, "shrunk to one slot");

    let facts = assert_bump_refreshes(&mut app, |app| {
        execute(app, OperationRequest::SetSongLooping { looping: false }).expect("looping edit");
    });
    assert!(!facts.looping, "looping fact refreshed");
}

#[test]
fn file_open_new_and_template_application_bump_and_refresh() {
    let (_directory, mut app, _id) = duration_app();
    let _ = duration_facts(&mut app);
    assert!(app.save_to("One", None), "saves first song");
    assert_bump_refreshes(&mut app, |app| {
        execute(app, OperationRequest::CycleSongBpm { delta: 1 }).expect("tempo edit");
    });
    assert!(app.save_to("Two", None), "saves changed song");
    let _ = duration_facts(&mut app);

    let revision = app.document_revision();
    execute(
        &mut app,
        OperationRequest::OpenSong {
            name: "One".to_owned(),
            flags: discard_flags(),
        },
    )
    .expect("open replaces");
    assert!(app.document_revision() > revision);
    let facts = assert_refreshed(&mut app);
    assert_eq!(facts.speed, 240, "opened file's duration refreshed");

    // Applying a library template is a committed document swap.
    execute(
        &mut app,
        OperationRequest::CreateTemplate {
            name: "Kit".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("template created");
    assert_bump_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::ApplyTemplate {
                name: "Kit".to_owned(),
            },
        )
        .expect("template applied");
    });

    // Creating a new song bumps; its empty arrangement is unmeasurable
    // before compile, so the refreshed read adds no compile.
    let revision = app.document_revision();
    execute(
        &mut app,
        OperationRequest::NewSong {
            flags: discard_flags(),
        },
    )
    .expect("new song");
    assert!(app.document_revision() > revision);
    reset_full_song_compiles();
    let error = execute(&mut app, OperationRequest::GetSongDuration)
        .expect_err("new song has empty arrangement");
    assert_eq!(error.message(), "the arrangement has no slots");
    assert_eq!(
        full_song_compiles(),
        0,
        "invalid range fails before compile"
    );
    assert!(!app.status_text().contains('~'), "omits duration");
}

#[test]
fn undo_and_redo_restores_bump_and_refresh() {
    let (_directory, mut app, _id) = duration_app();
    let original = duration_facts(&mut app);
    assert_bump_refreshes(&mut app, |app| {
        execute(app, OperationRequest::CycleSongBpm { delta: 1 }).expect("tempo edit");
    });

    let revision = app.document_revision();
    execute(&mut app, OperationRequest::Undo).expect("undo");
    assert!(app.document_revision() > revision);
    let restored = assert_refreshed(&mut app);
    assert_eq!(
        restored, original,
        "undo restored the original document facts"
    );

    let revision = app.document_revision();
    execute(&mut app, OperationRequest::Redo).expect("redo");
    assert!(app.document_revision() > revision);
    let redone = assert_refreshed(&mut app);
    assert!(redone.speed != original.speed, "redo restored the edit");
}

#[test]
fn batch_commit_and_api_mutation_bump_and_refresh() {
    let (_directory, mut app, _id) = duration_app();
    let _ = duration_facts(&mut app);

    let facts = assert_bump_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::ApplyOps {
                ops: vec![OperationRequest::SetSongLooping { looping: false }],
            },
        )
        .expect("changed batch");
    });
    assert!(!facts.looping, "batch commit refreshed looping");

    let revision = app.document_revision();
    reset_full_song_compiles();
    execute(
        &mut app,
        OperationRequest::ApplyOps {
            ops: vec![OperationRequest::SetSongLooping { looping: false }],
        },
    )
    .expect("unchanged batch");
    assert_eq!(
        app.document_revision(),
        revision,
        "unchanged batch takes no commit"
    );
    assert_eq!(full_song_compiles(), 0);
    let _ = app.status_text();
    assert_eq!(full_song_compiles(), 0, "cached duration reused");

    let facts = assert_bump_refreshes(&mut app, |app| {
        execute_from_api(app, OperationRequest::DuplicateArrangementSlot { slot: 0 })
            .expect("API document mutation");
    });
    assert_eq!(facts.estimated_seconds, 4.0, "duplicated slot refreshed");
}

#[test]
fn failed_validation_refusals_no_ops_and_no_op_stacks_do_not_bump() {
    let (_directory, mut app, id) = duration_app();
    let facts = duration_facts(&mut app);
    let revision = app.document_revision();
    reset_full_song_compiles();

    let invalid = execute(
        &mut app,
        OperationRequest::RenamePattern {
            pattern_id: id,
            name: String::new(),
        },
    )
    .expect_err("invalid pattern name");
    assert_eq!(invalid.code(), "validation_failed");
    let refused = execute(
        &mut app,
        OperationRequest::DeletePattern {
            pattern_id: id,
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("referenced delete needs confirm");
    assert_eq!(refused.code(), "confirmation_needed");
    let unchanged = execute(&mut app, OperationRequest::SetSongLooping { looping: true })
        .expect("same looping is a no-op");
    assert_eq!(
        unchanged,
        OperationOutput::App(crate::ui::operations::AppOutput::SongLoopingUpdated {
            looping: true,
            changed: false,
        })
    );
    let undo = execute(&mut app, OperationRequest::Undo).expect_err("empty undo");
    assert_eq!(undo.code(), "validation_failed");
    let redo = execute(&mut app, OperationRequest::Redo).expect_err("empty redo");
    assert_eq!(redo.code(), "validation_failed");
    let batch = execute(
        &mut app,
        OperationRequest::ApplyOps {
            ops: vec![
                OperationRequest::SetSongLooping { looping: false },
                OperationRequest::RenamePattern {
                    pattern_id: id,
                    name: String::new(),
                },
            ],
        },
    )
    .expect_err("failing batch discards");
    assert_eq!(batch.code(), "validation_failed");

    assert_eq!(
        app.document_revision(),
        revision,
        "rejected work never bumps"
    );
    assert_eq!(full_song_compiles(), 0);
    assert_eq!(
        duration_facts(&mut app),
        facts,
        "document and cache untouched"
    );
    assert_eq!(full_song_compiles(), 0);
}

#[test]
fn reads_do_not_bump_or_compile_again() {
    let (_directory, mut app, _id) = duration_app();
    let _ = duration_facts(&mut app);
    let revision = app.document_revision();
    reset_full_song_compiles();

    execute(&mut app, OperationRequest::GetSongDuration).expect("duration");
    execute(&mut app, OperationRequest::GetSongGenerator).expect("generator");
    execute(&mut app, OperationRequest::GetSong).expect("song");
    execute(&mut app, OperationRequest::GetLibrary).expect("library");
    execute(&mut app, OperationRequest::GetPlayback).expect("playback");
    execute(&mut app, OperationRequest::ListSongs).expect("songs");
    let _ = app.status_text();

    assert_eq!(app.document_revision(), revision);
    assert_eq!(full_song_compiles(), 0);
}

#[test]
fn runtime_ui_and_transport_state_do_not_bump_or_compile() {
    let (_directory, mut app, _id, position) = duration_app_with_position();
    let _ = duration_facts(&mut app);
    let revision = app.document_revision();
    reset_full_song_compiles();

    app.move_song_selection(1);
    app.song_pool_scroll = 3;
    app.song_arrangement_scroll = 2;
    app.song_focus = crate::ui::song::SongPane::Arrangement;
    app.help_open = true;
    app.song_info = true;
    app.warnings_open = true;
    app.step_view = None;
    app.cursor = None;
    app.set_status("working");
    app.set_tab(crate::ui::screen::Tab::Library);
    app.set_tab(crate::ui::screen::Tab::Song);
    app.chat.focus = crate::ui::chat::ChatFocus::Transcript;
    app.chat.live_text = "thinking".to_owned();
    app.chat.scroll_offset = 4;
    app.chat.run = crate::ui::chat::state::RunState::Running {
        started_at: std::time::Instant::now(),
    };
    *position.borrow_mut() = Some(crate::audio::StepPosition { slot: 0, step: 5 });
    app.refresh_playback_view();
    app.tick();

    assert_eq!(
        app.document_revision(),
        revision,
        "runtime UI state never bumps"
    );
    let _ = app.status_text();
    assert_eq!(full_song_compiles(), 0, "runtime changes add no compiles");

    // Playback start/stop changes transport state only; the start compile is
    // outside the derived-fact budget.
    execute(&mut app, OperationRequest::StartSongPlayback).expect("start playback");
    reset_full_song_compiles();
    assert_eq!(
        app.document_revision(),
        revision,
        "starting playback never bumps"
    );
    let _ = app.status_text();
    assert_eq!(
        full_song_compiles(),
        0,
        "status reuses cached duration during playback"
    );
    execute(&mut app, OperationRequest::StopPlayback).expect("stop playback");
    assert_eq!(
        app.document_revision(),
        revision,
        "stopping playback never bumps"
    );
    let _ = app.status_text();
    assert_eq!(full_song_compiles(), 0);
}

#[test]
fn dry_run_regeneration_preview_does_not_bump_or_compile() {
    let (_directory, mut app, _log) = super::app();
    super::generated(&mut app);
    let id = app
        .selected_pool()
        .expect("a generated pattern is selected");
    let _ = duration_facts(&mut app);
    let revision = app.document_revision();
    reset_full_song_compiles();

    execute(
        &mut app,
        OperationRequest::RegeneratePattern {
            pattern_id: id,
            keep_seed: false,
            seed: Some(42),
            dry_run: true,
            overrides: None,
            freeze: Vec::new(),
        },
    )
    .expect("dry-run preview succeeds");
    assert_eq!(app.document_revision(), revision, "preview never bumps");
    let _ = app.status_text();
    assert_eq!(full_song_compiles(), 0, "preview never compiles the song");
}

#[test]
fn keyboard_undo_redo_still_marks_the_restored_revision() {
    let (_directory, mut app, _id) = duration_app();
    let _ = duration_facts(&mut app);
    execute(&mut app, OperationRequest::CycleSongBpm { delta: 1 }).expect("edit");
    let edited_revision = app.document_revision();
    press_with(
        &mut app,
        ratatui::crossterm::event::KeyCode::Char('z'),
        KeyModifiers::CONTROL,
    );
    assert!(app.document_revision() > edited_revision, "GUI undo bumps");
    assert_refreshed(&mut app);
    let after_undo = app.document_revision();
    press_with(
        &mut app,
        ratatui::crossterm::event::KeyCode::Char('y'),
        KeyModifiers::CONTROL,
    );
    assert!(app.document_revision() > after_undo, "GUI redo bumps");
    assert_refreshed(&mut app);
}
