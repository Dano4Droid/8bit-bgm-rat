//! Undo/redo, file open/replace, new song, template application, batch/API
//! commits, and direct-mutation fixtures refresh the cached Song rows.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::derived_analysis_support::draw_song_page;
use super::derived_rows_support::{
    assert_bump_rows_refreshes, assert_cached_matches_fresh, assert_rows_refreshed, rows_app,
    warned_pattern,
};
use super::press_with;
use crate::ui::operations::{ConfirmFlags, OperationRequest, execute, execute_from_api};
use crate::ui::test_support::{full_song_compiles, reset_full_song_compiles};

fn discard_flags() -> ConfirmFlags {
    ConfirmFlags {
        discard: true,
        overwrite: false,
        confirm: false,
    }
}

#[test]
fn undo_redo_open_replace_new_template_and_direct_fixture_refresh_rows() {
    let (_directory, mut app, _log) = super::app();
    super::generated(&mut app);
    let warned = app.song().expect("song").patterns[1].id;
    let original = assert_rows_refreshed(&mut app);

    let renamed = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::RenamePattern {
                pattern_id: warned,
                name: "Edited".to_owned(),
            },
        )
        .expect("rename");
    });
    assert_eq!(renamed.pool_rows[1][1], "Edited");

    let undone = assert_bump_rows_refreshes(&mut app, |app| {
        execute(app, OperationRequest::Undo).expect("undo");
    });
    assert_eq!(undone.pool_rows[1][1], original.pool_rows[1][1]);
    let redone = assert_bump_rows_refreshes(&mut app, |app| {
        execute(app, OperationRequest::Redo).expect("redo");
    });
    assert_eq!(redone.pool_rows[1][1], "Edited");

    let keyboard_undo = assert_bump_rows_refreshes(&mut app, |app| {
        press_with(app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    });
    assert_eq!(keyboard_undo.pool_rows[1][1], original.pool_rows[1][1]);
    let keyboard_redo = assert_bump_rows_refreshes(&mut app, |app| {
        press_with(app, KeyCode::Char('y'), KeyModifiers::CONTROL);
    });
    assert_eq!(keyboard_redo.pool_rows[1][1], "Edited");

    // File save/open replaces the document and refreshes the rows.
    assert!(app.save_to("One", None), "save edited song");
    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::RenamePattern {
                pattern_id: warned,
                name: "Saved".to_owned(),
            },
        )
        .expect("rename before save");
    });
    assert_eq!(rows.pool_rows[1][1], "Saved");
    assert!(app.save_to("Two", None), "save changed song");
    let reopened = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::OpenSong {
                name: "One".to_owned(),
                flags: discard_flags(),
            },
        )
        .expect("open one");
    });
    assert_eq!(reopened.pool_rows[1][1], "Edited");
    let second = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::OpenSong {
                name: "Two".to_owned(),
                flags: discard_flags(),
            },
        )
        .expect("open two");
    });
    assert_eq!(second.pool_rows[1][1], "Saved");

    // Applying a library template is a committed document swap.
    execute(
        &mut app,
        OperationRequest::CreateTemplate {
            name: "Kit".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("create template");
    let _ = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::ApplyTemplate {
                name: "Kit".to_owned(),
            },
        )
        .expect("apply template");
    });

    // Creating a new song clears the rows entirely.
    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::NewSong {
                flags: discard_flags(),
            },
        )
        .expect("new song");
    });
    assert!(rows.pool_rows.is_empty());
    assert!(rows.arrangement_rows.is_empty());
    let page = draw_song_page(&mut app, 120, 40);
    assert!(page.contains("pattern pool  0 patterns"), "{page}");

    // A direct mutation fixture bumps through the production edit hook.
    let (_directory, mut app) = rows_app();
    let unknown = 424_242;
    let before = assert_rows_refreshed(&mut app);
    let revision = app.document_revision();
    app.song
        .as_mut()
        .expect("open song")
        .arrangement
        .push(unknown);
    app.mark_edited();
    assert!(app.document_revision() > revision);
    let rows = assert_rows_refreshed(&mut app);
    assert_eq!(
        rows.arrangement_rows.len(),
        before.arrangement_rows.len() + 1
    );
    assert_eq!(
        rows.arrangement_rows.last().expect("new slot")[2],
        "MISSING"
    );
    assert_eq!(rows.uses(unknown), 1);
}

#[test]
fn batch_and_api_mutations_refresh_rows_and_unchanged_batch_adds_no_compile() {
    let (_directory, mut app) = rows_app();
    let warned = warned_pattern(&app);
    let _ = assert_rows_refreshed(&mut app);

    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::ApplyOps {
                ops: vec![
                    OperationRequest::RenamePattern {
                        pattern_id: warned,
                        name: "Batch".to_owned(),
                    },
                    OperationRequest::DuplicateArrangementSlot { slot: 0 },
                ],
            },
        )
        .expect("changed batch");
    });
    assert_eq!(rows.pool_rows[1][1], "Batch");
    assert_eq!(rows.arrangement_rows.len(), 11);

    let revision = app.document_revision();
    reset_full_song_compiles();
    execute(
        &mut app,
        OperationRequest::ApplyOps {
            ops: vec![OperationRequest::SetPlayRange {
                play_start: None,
                play_end: Some(0),
            }],
        },
    )
    .expect("range batch");
    assert!(
        app.document_revision() > revision,
        "changed range batch bumps"
    );
    let after_range = assert_cached_matches_fresh(&app);
    let revision = app.document_revision();
    reset_full_song_compiles();
    execute(
        &mut app,
        OperationRequest::ApplyOps {
            ops: vec![OperationRequest::SetPlayRange {
                play_start: None,
                play_end: Some(0),
            }],
        },
    )
    .expect("unchanged batch");
    assert_eq!(
        app.document_revision(),
        revision,
        "unchanged batch takes no commit"
    );
    assert_eq!(full_song_compiles(), 0, "unchanged batch adds no compile");
    assert_eq!(assert_cached_matches_fresh(&app), after_range);

    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute_from_api(app, OperationRequest::DuplicateArrangementSlot { slot: 2 })
            .expect("API document mutation");
    });
    assert_eq!(rows.arrangement_rows.len(), 12);
    assert_eq!(rows.slot_pattern_index(3), Some(1));
}
