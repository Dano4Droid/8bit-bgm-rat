//! Every committed song change bumps the document revision and refreshes the
//! shared duration on the next read.

use ratatui::crossterm::event::KeyModifiers;

use super::derived_duration_support::{
    assert_bump_refreshes, assert_refreshed, discard_flags, duration_app, duration_facts,
};
use super::press_with;
use crate::ui::operations::{
    ConfirmFlags, LibraryKind as OpLibraryKind, OperationRequest, execute, execute_from_api,
};
use crate::ui::test_support::{full_song_compiles, reset_full_song_compiles};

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
