//! Runtime-only UI/transport changes, reads, previews, and rejected edits
//! never bump the document revision or add compiles.

use super::derived_duration_support::{duration_app, duration_app_with_position, duration_facts};
use crate::ui::operations::{ConfirmFlags, OperationOutput, OperationRequest, execute};
use crate::ui::test_support::{full_song_compiles, reset_full_song_compiles};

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
