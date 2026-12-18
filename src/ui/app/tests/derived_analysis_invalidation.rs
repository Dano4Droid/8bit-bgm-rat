//! Every committed song change bumps the document revision and refreshes the
//! cached full analysis, loop seam and warning surfaces on the next read/render.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::derived_analysis_support::{
    analysis_app, analyze, assert_analysis_refreshed, assert_bump_analysis_refreshes,
};
use super::derived_duration_support::discard_flags;
use super::press_with;
use crate::model::chord::ChordMask;
use crate::ui::operations::{
    ConfirmFlags, LibraryKind as OpLibraryKind, OperationRequest, execute, execute_from_api,
};
use crate::ui::test_support::{full_song_compiles, reset_full_song_compiles};

#[test]
fn metadata_pattern_chord_and_arrangement_edits_refresh_analysis_and_header() {
    let (_directory, mut app, id) = analysis_app();
    let original = assert_analysis_refreshed(&mut app, 1);
    assert!(original.loop_seam.is_some());

    let metadata = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(
                app,
                OperationRequest::SetSongMetadata {
                    title: Some("Title".to_owned()),
                    author: None,
                    notes: None,
                },
            )
            .expect("metadata edit");
        },
        1,
    );
    assert_eq!(
        metadata.duration.as_ref().expect("measurable").play_start,
        0
    );

    let renamed = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(
                app,
                OperationRequest::RenamePattern {
                    pattern_id: id,
                    name: "Lead".to_owned(),
                },
            )
            .expect("pattern edit");
        },
        1,
    );
    assert!(
        renamed.patterns[0]
            .warnings
            .iter()
            .any(|warning| warning.contains("(Lead)")),
        "analysis warnings refresh with the pattern name"
    );

    let changed = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(
                app,
                OperationRequest::SetChordSpan {
                    pattern_id: id,
                    loc: 0,
                    notes: ChordMask::parse("209019030909").expect("C mask"),
                    base: None,
                },
            )
            .expect("chord edit");
        },
        1,
    );
    assert_eq!(
        changed.loop_seam.as_ref().map(|seam| seam.warning.as_str()),
        Some("same chord (C) across loop seam"),
        "seam finding refreshes with the boundary chord span"
    );

    let inserted = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(
                app,
                OperationRequest::InsertArrangementReference {
                    pattern_id: id,
                    slot: 1,
                },
            )
            .expect("arrangement edit");
        },
        1,
    );
    assert_eq!(inserted.arrangement.len(), 2);
}

#[test]
fn generator_library_play_range_and_looping_edits_refresh_analysis() {
    let (_directory, mut app, id) = analysis_app();
    let original = assert_analysis_refreshed(&mut app, 1);

    let tempo = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(app, OperationRequest::CycleSongBpm { delta: 1 }).expect("tempo edit");
        },
        1,
    );
    assert_ne!(
        tempo.duration, original.duration,
        "generator tempo edit refreshes the shared duration facts"
    );

    let tone_id = app.song().expect("song").libraries.tones[0].id;
    let _ = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(
                app,
                OperationRequest::RenameLibraryItem {
                    kind: OpLibraryKind::Tones,
                    id: tone_id,
                    name: "Renamed tone".to_owned(),
                },
            )
            .expect("library edit");
        },
        1,
    );

    let two_slots = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(
                app,
                OperationRequest::InsertArrangementReference {
                    pattern_id: id,
                    slot: 1,
                },
            )
            .expect("arrangement edit");
        },
        1,
    );
    assert_eq!(two_slots.arrangement.len(), 2);

    let ranged = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(
                app,
                OperationRequest::SetPlayRange {
                    play_start: None,
                    play_end: Some(0),
                },
            )
            .expect("range edit");
        },
        1,
    );
    assert_eq!(ranged.duration.as_ref().expect("measurable").play_end, 0);

    let unlooped = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(app, OperationRequest::SetSongLooping { looping: false })
                .expect("looping edit");
        },
        1,
    );
    assert!(unlooped.loop_seam.is_none(), "looping off clears the seam");

    let looped = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(app, OperationRequest::SetSongLooping { looping: true }).expect("looping edit");
        },
        1,
    );
    assert!(looped.loop_seam.is_some(), "looping on restores the seam");
}

#[test]
fn file_open_new_and_template_application_refresh_analysis() {
    let (_directory, mut app, _id) = analysis_app();
    let original = assert_analysis_refreshed(&mut app, 1);
    assert!(app.save_to("One", None), "saves first song");
    let edited = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(app, OperationRequest::CycleSongBpm { delta: 1 }).expect("tempo edit");
        },
        1,
    );
    assert!(app.save_to("Two", None), "saves changed song");

    let reopened = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(
                app,
                OperationRequest::OpenSong {
                    name: "One".to_owned(),
                    flags: discard_flags(),
                },
            )
            .expect("open replaces");
        },
        1,
    );
    assert_eq!(
        reopened, original,
        "open refreshed the saved document facts"
    );

    let second = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(
                app,
                OperationRequest::OpenSong {
                    name: "Two".to_owned(),
                    flags: discard_flags(),
                },
            )
            .expect("open replaces");
        },
        1,
    );
    assert_eq!(second, edited, "opening another song refreshes analysis");

    execute(
        &mut app,
        OperationRequest::CreateTemplate {
            name: "Kit".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("template created");
    let templated = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(
                app,
                OperationRequest::ApplyTemplate {
                    name: "Kit".to_owned(),
                },
            )
            .expect("template applied");
        },
        1,
    );
    assert!(templated.loop_seam.is_some());

    let fresh = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(
                app,
                OperationRequest::NewSong {
                    flags: discard_flags(),
                },
            )
            .expect("new song");
        },
        0,
    );
    assert!(fresh.duration.is_none());
    assert!(fresh.loop_seam.is_none());
}

#[test]
fn undo_redo_keyboard_batch_and_api_mutations_refresh_analysis() {
    let (_directory, mut app, _id) = analysis_app();
    let original = assert_analysis_refreshed(&mut app, 1);

    let edited = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(app, OperationRequest::CycleSongBpm { delta: 1 }).expect("tempo edit");
        },
        1,
    );
    let undone = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(app, OperationRequest::Undo).expect("undo");
        },
        1,
    );
    assert_eq!(undone, original, "undo restores the original analysis");
    let redone = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(app, OperationRequest::Redo).expect("redo");
        },
        1,
    );
    assert_eq!(redone, edited, "redo restores the edited analysis");

    let keyboard_undo = assert_bump_analysis_refreshes(
        &mut app,
        |app| press_with(app, KeyCode::Char('z'), KeyModifiers::CONTROL),
        1,
    );
    assert_eq!(keyboard_undo, original);
    let keyboard_redo = assert_bump_analysis_refreshes(
        &mut app,
        |app| press_with(app, KeyCode::Char('y'), KeyModifiers::CONTROL),
        1,
    );
    assert_eq!(keyboard_redo, edited);

    let batch = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute(
                app,
                OperationRequest::ApplyOps {
                    ops: vec![OperationRequest::SetSongLooping { looping: false }],
                },
            )
            .expect("changed batch");
        },
        1,
    );
    assert!(batch.loop_seam.is_none(), "batch commit refreshed analysis");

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
    assert_eq!(analyze(&mut app), batch);
    assert_eq!(full_song_compiles(), 0, "cached analysis reused");

    let api = assert_bump_analysis_refreshes(
        &mut app,
        |app| {
            execute_from_api(app, OperationRequest::DuplicateArrangementSlot { slot: 0 })
                .expect("API document mutation");
        },
        1,
    );
    assert_eq!(api.arrangement.len(), 2);
}
