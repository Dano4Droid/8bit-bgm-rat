//! Runtime-only UI/transport state, failed edits, and no-op work add no
//! compiles and never bump the revision for the cached analysis/seam.

use super::derived_analysis_support::{analysis_app_with_position, analyze, fresh_seam};
use crate::ui::operations::{OperationRequest, execute};
use crate::ui::test_support::{full_song_compiles, reset_full_song_compiles};

#[test]
fn runtime_ui_and_transport_state_add_no_compiles_for_analysis() {
    let (_directory, mut app, _id, position) = analysis_app_with_position();
    let first = analyze(&mut app);
    assert!(first.duration.is_some());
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
        "runtime state never bumps"
    );
    let _ = app.status_text();
    assert_eq!(
        full_song_compiles(),
        0,
        "runtime state adds no compile across status and popup"
    );
    assert_eq!(analyze(&mut app), first);
    assert_eq!(first.loop_seam, fresh_seam(&app));
    app.warnings_open = false;

    // Playback start/stop changes transport state only; the start compile is
    // outside the derived-fact budget.
    execute(&mut app, OperationRequest::StartSongPlayback).expect("start playback");
    reset_full_song_compiles();
    assert_eq!(app.document_revision(), revision, "playback never bumps");
    let status = app.status_text();
    assert!(status.contains('~'), "status shows the cached duration");
    assert_eq!(analyze(&mut app), first);
    assert_eq!(
        full_song_compiles(),
        0,
        "derived cache reused during playback"
    );
    execute(&mut app, OperationRequest::StopPlayback).expect("stop playback");
    assert_eq!(app.document_revision(), revision, "stopping never bumps");
    let _ = app.status_text();
    assert_eq!(analyze(&mut app), first);
    assert_eq!(full_song_compiles(), 0);

    // Rejected edits never bump and leave the analysis cache untouched.
    reset_full_song_compiles();
    let pattern_id = app.selected_pool().expect("pattern");
    let error = execute(
        &mut app,
        OperationRequest::RenamePattern {
            pattern_id,
            name: String::new(),
        },
    )
    .expect_err("invalid pattern name");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(app.document_revision(), revision);
    assert_eq!(full_song_compiles(), 0);
    assert_eq!(analyze(&mut app), first);
}
