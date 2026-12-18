//! Runtime-only UI and transport state never bumps the document revision,
//! never adds full-song compiles, and never changes the cached Song rows.

use ratatui::crossterm::event::KeyCode;

use super::derived_analysis_support::draw_song_page;
use super::derived_rows_support::{assert_cached_matches_fresh, rows_app, rows_app_with_position};
use super::song_warnings_support::page_text;
use super::{press, press_with};
use crate::ui::operations::{OperationRequest, execute};
use crate::ui::song::SongPane;
use crate::ui::test_support::{full_song_compiles, reset_full_song_compiles};

#[test]
fn repeated_frames_cursor_scroll_selection_tab_and_overlays_add_no_compiles_or_bumps() {
    let (_directory, mut app) = rows_app();
    let _ = page_text(&mut app, 120, 40);
    let rows = assert_cached_matches_fresh(&app);
    let revision = app.document_revision();
    reset_full_song_compiles();

    for _ in 0..3 {
        let _ = page_text(&mut app, 120, 40);
        let _ = draw_song_page(&mut app, 120, 40);
    }
    assert_eq!(full_song_compiles(), 0, "repeated frames add no compile");

    app.move_song_selection(2);
    app.song_pool_scroll = 4;
    app.song_arrangement_scroll = 2;
    app.arrangement_selection = 1;
    app.song_focus = SongPane::Arrangement;
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::PageUp);
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.song_focus, SongPane::Pool);
    app.song_info = true;
    app.warnings_open = true;
    let _ = page_text(&mut app, 120, 40);
    app.song_info = false;
    app.warnings_open = false;
    app.help_open = true;
    app.set_status("working");
    app.set_tab(crate::ui::screen::Tab::Library);
    app.set_tab(crate::ui::screen::Tab::Song);
    app.chat.focus = crate::ui::chat::ChatFocus::Transcript;
    app.chat.live_text = "thinking".to_owned();
    app.chat.scroll_offset = 4;
    app.chat.run = crate::ui::chat::state::RunState::Running {
        started_at: std::time::Instant::now(),
    };
    app.tick();
    let _ = page_text(&mut app, 120, 40);
    let status = app.status_text();
    assert!(
        status.contains("working"),
        "status message rendered: {status}"
    );
    let _ = draw_song_page(&mut app, 120, 40);

    assert_eq!(
        app.document_revision(),
        revision,
        "runtime UI state never bumps the revision"
    );
    assert_eq!(full_song_compiles(), 0, "runtime UI state adds no compile");
    assert_eq!(assert_cached_matches_fresh(&app), rows);
    let _ = press_with(
        &mut app,
        KeyCode::Char('z'),
        ratatui::crossterm::event::KeyModifiers::CONTROL,
    );
    assert_eq!(app.document_revision(), revision, "empty undo never bumps");
}

#[test]
fn playback_position_and_transport_state_do_not_bump_or_add_compiles() {
    let (_directory, mut app, position) = rows_app_with_position();
    let unknown_slot = app.song().expect("song").arrangement.len() - 1;
    execute(
        &mut app,
        OperationRequest::RemoveArrangementSlot { slot: unknown_slot },
    )
    .expect("remove unknown slot for playback");
    let _ = page_text(&mut app, 120, 40);
    let rows = assert_cached_matches_fresh(&app);
    let revision = app.document_revision();
    reset_full_song_compiles();

    *position.borrow_mut() = Some(crate::audio::StepPosition { slot: 1, step: 5 });
    app.refresh_playback_view();
    app.tick();
    let _ = page_text(&mut app, 120, 40);
    assert_eq!(app.document_revision(), revision, "position never bumps");
    assert_eq!(full_song_compiles(), 0, "position redraw adds no compile");
    assert_eq!(assert_cached_matches_fresh(&app), rows);

    execute(&mut app, OperationRequest::StartSongPlayback).expect("start playback");
    reset_full_song_compiles();
    assert_eq!(app.document_revision(), revision, "playback never bumps");
    let _ = app.status_text();
    let _ = page_text(&mut app, 120, 40);
    assert_eq!(full_song_compiles(), 0, "playing frames reuse cached facts");
    assert_eq!(assert_cached_matches_fresh(&app), rows);

    execute(&mut app, OperationRequest::StopPlayback).expect("stop playback");
    assert_eq!(app.document_revision(), revision, "stopping never bumps");
    let _ = page_text(&mut app, 120, 40);
    assert_eq!(full_song_compiles(), 0);
    assert_eq!(assert_cached_matches_fresh(&app), rows);
}

#[test]
fn rejected_edits_do_not_bump_or_change_cached_rows() {
    let (_directory, mut app) = rows_app();
    let _ = page_text(&mut app, 120, 40);
    let rows = assert_cached_matches_fresh(&app);
    let revision = app.document_revision();
    reset_full_song_compiles();

    let id = app.selected_pool().expect("selected pattern");
    let error = execute(
        &mut app,
        OperationRequest::RenamePattern {
            pattern_id: id,
            name: String::new(),
        },
    )
    .expect_err("invalid pattern name");
    assert_eq!(error.code(), "validation_failed");
    let error = execute(
        &mut app,
        OperationRequest::SetPatternLayout {
            pattern_id: id,
            layout: Some(crate::model::layout::Layout {
                sub: true,
                drums: false,
                reverb: true,
            }),
        },
    )
    .expect_err("illegal layout");
    assert_eq!(error.code(), "validation_failed");

    assert_eq!(app.document_revision(), revision);
    assert_eq!(full_song_compiles(), 0);
    assert_eq!(assert_cached_matches_fresh(&app), rows);
}
