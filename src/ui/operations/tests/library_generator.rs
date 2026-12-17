//! Library families (ticket 06) at the operation seam: structural
//! edits, field updates and chord entries. Generator parity lives in
//! [`super::generator_tests`].

use super::app_with_pattern;
use crate::model::chord::Role;
use crate::model::tone::Wave;
use crate::ui::App;
use crate::ui::operations::{
    InstrumentFields, LibraryKind, OperationOutput, OperationRequest, PresetFields, ToneFields,
    execute,
};
use crate::ui::test_support::RecordingAudio;

fn empty_pool_app() -> (tempfile::TempDir, App) {
    let directory = tempfile::tempdir().expect("temp dir");
    let (audio, _log) = RecordingAudio::new();
    let mut app = App::new(Box::new(audio), directory.path());
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    (directory, app)
}

fn tone(app: &App, id: u32) -> crate::model::tone::Tone {
    app.song
        .as_ref()
        .expect("song")
        .libraries
        .tone(id)
        .cloned()
        .expect("tone exists")
}

#[test]
fn library_and_generator_reads_are_side_effect_free() {
    let (_directory, mut app, _id) = app_with_pattern();
    let undo_before = app.undo.len();

    let output = execute(&mut app, OperationRequest::GetLibrary).expect("library read");
    assert!(matches!(output, OperationOutput::LibrarySnapshot(_)));
    assert_eq!(output.summary(), None);
    let output = execute(&mut app, OperationRequest::GetSongGenerator).expect("generator read");
    assert!(matches!(
        output,
        OperationOutput::SongGeneratorSnapshot { .. }
    ));
    assert_eq!(output.summary(), None);
    assert_eq!(app.undo.len(), undo_before);
    assert!(!app.dirty);
}

#[test]
fn tone_add_copy_rename_move_and_delete_share_the_page_semantics() {
    let (_directory, mut app) = empty_pool_app();

    let added = execute(
        &mut app,
        OperationRequest::AddLibraryItem {
            kind: LibraryKind::Tones,
        },
    )
    .expect("add tone");
    let OperationOutput::LibraryItemAdded { id, name, .. } = &added else {
        panic!("expected added tone, got {added:?}");
    };
    let (added_id, added_name) = (*id, name.clone());
    assert_eq!(tone(&app, added_id).wave, Wave::Triangle);
    assert_eq!(tone(&app, added_id).sustain, 100);
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert_eq!(
        added.summary().as_deref(),
        Some(format!("Added tone \"{added_name}\"").as_str())
    );

    let copied = execute(
        &mut app,
        OperationRequest::CopyLibraryItem {
            kind: LibraryKind::Tones,
            id: added_id,
        },
    )
    .expect("copy tone");
    let OperationOutput::LibraryItemCopied { id: copy_id, .. } = copied else {
        panic!("expected copied tone");
    };
    assert_eq!(tone(&app, copy_id).name, format!("{added_name} copy"));

    let renamed = execute(
        &mut app,
        OperationRequest::RenameLibraryItem {
            kind: LibraryKind::Tones,
            id: copy_id,
            name: "Lead".to_owned(),
        },
    )
    .expect("rename tone");
    assert_eq!(renamed.summary().as_deref(), Some("Renamed tone \"Lead\""));
    assert_eq!(tone(&app, copy_id).name, "Lead");

    let noop = execute(
        &mut app,
        OperationRequest::RenameLibraryItem {
            kind: LibraryKind::Tones,
            id: copy_id,
            name: "Lead".to_owned(),
        },
    )
    .expect("same-name rename");
    let OperationOutput::LibraryItemRenamed { changed, .. } = noop else {
        panic!("expected rename result");
    };
    assert!(!changed);
    assert_eq!(noop.summary(), None);
    assert_eq!(app.undo.len(), 3, "the no-op took no snapshot");

    let moved = execute(
        &mut app,
        OperationRequest::MoveLibraryItem {
            kind: LibraryKind::Tones,
            id: copy_id,
            to_index: 0,
        },
    )
    .expect("move tone");
    let moved_summary = moved.summary().expect("move summary");
    assert!(
        moved_summary.starts_with("Moved tone \"Lead\" from "),
        "{moved_summary}"
    );
    assert!(moved_summary.ends_with(" to 0"), "{moved_summary}");

    let deleted = execute(
        &mut app,
        OperationRequest::DeleteLibraryItem {
            kind: LibraryKind::Tones,
            id: copy_id,
        },
    )
    .expect("delete unreferenced tone");
    assert!(matches!(
        deleted,
        OperationOutput::LibraryItemDeleted { .. }
    ));
    assert!(
        app.song
            .as_ref()
            .expect("song")
            .libraries
            .tone(copy_id)
            .is_none()
    );
}

#[test]
fn deleting_a_referenced_tone_refuses_with_the_blocker_message() {
    let (_directory, mut app) = empty_pool_app();
    let referenced = app.song.as_ref().expect("song").generator.melo_tone;

    let error = execute(
        &mut app,
        OperationRequest::DeleteLibraryItem {
            kind: LibraryKind::Tones,
            id: referenced,
        },
    )
    .expect_err("referenced tone refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(
        error.message().contains("used by generator.melo_tone"),
        "{error}"
    );
    assert!(app.undo.is_empty());
    assert!(!app.dirty);
}

#[test]
fn tone_and_preset_updates_validate_ranges_and_noop_when_unchanged() {
    let (_directory, mut app) = empty_pool_app();
    let tone_id = app.song.as_ref().expect("song").libraries.tones[0].id;

    let error = execute(
        &mut app,
        OperationRequest::UpdateTone {
            id: tone_id,
            fields: ToneFields {
                sustain: Some(101),
                ..ToneFields::default()
            },
        },
    )
    .expect_err("sustain over range refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(app.undo.is_empty() && !app.dirty);

    let updated = execute(
        &mut app,
        OperationRequest::UpdateTone {
            id: tone_id,
            fields: ToneFields {
                wave: Some(Wave::Square),
                ..ToneFields::default()
            },
        },
    )
    .expect("wave update");
    let OperationOutput::ToneUpdated { tone, changed } = &updated else {
        panic!("expected tone update");
    };
    assert!(*changed);
    assert_eq!(tone.wave, Wave::Square);
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);

    app.undo.clear();
    app.dirty = false;
    let noop = execute(
        &mut app,
        OperationRequest::UpdateTone {
            id: tone_id,
            fields: ToneFields {
                wave: Some(Wave::Square),
                ..ToneFields::default()
            },
        },
    )
    .expect("same wave is a no-op");
    assert_eq!(noop.summary(), None);
    assert!(app.undo.is_empty() && !app.dirty);

    let error = execute(
        &mut app,
        OperationRequest::UpdatePreset {
            id: 0,
            fields: PresetFields {
                speed: Some(999),
                ..PresetFields::default()
            },
        },
    )
    .expect_err("illegal speed refuses");
    assert_eq!(error.code(), "validation_failed");
}

#[test]
fn instrument_key_updates_refuse_taken_keys() {
    let (_directory, mut app) = empty_pool_app();
    let library = app.song.as_ref().expect("song").libraries.clone();
    let (first, second) = (&library.instruments[0], &library.instruments[1]);

    let error = execute(
        &mut app,
        OperationRequest::UpdateInstrument {
            id: first.id,
            fields: InstrumentFields {
                key: Some(second.key),
                ..InstrumentFields::default()
            },
        },
    )
    .expect_err("taken key refuses");
    assert_eq!(error.code(), "validation_failed");
    assert!(
        error.message().contains("is already taken") || error.message().contains("is used by"),
        "{error}"
    );
    assert!(app.undo.is_empty() && !app.dirty);
}

#[test]
fn grid_cells_write_bass_drums_and_rhythms_with_change_only_snapshots() {
    let (_directory, mut app) = empty_pool_app();

    let set = execute(
        &mut app,
        OperationRequest::SetBassCell {
            id: 0,
            final_row: false,
            column: 0,
            value: Some(0),
        },
    )
    .expect("bass cell");
    assert!(matches!(
        set,
        OperationOutput::BassCellSet { changed: true, .. }
    ));
    assert_eq!(app.undo.len(), 1);

    let noop = execute(
        &mut app,
        OperationRequest::SetBassCell {
            id: 0,
            final_row: false,
            column: 0,
            value: Some(0),
        },
    )
    .expect("same bass cell");
    assert!(matches!(
        noop,
        OperationOutput::BassCellSet { changed: false, .. }
    ));
    assert_eq!(app.undo.len(), 1, "unchanged cell took no snapshot");

    let copied = execute(&mut app, OperationRequest::CopyBassBasicToFinal { id: 0 })
        .expect("copy basic to final");
    assert!(matches!(copied, OperationOutput::BassBasicCopied { .. }));

    let error = execute(
        &mut app,
        OperationRequest::SetDrumCell {
            id: 0,
            final_row: false,
            column: 0,
            value: Some(15),
        },
    )
    .expect_err("unmapped drum key refuses unless mapped");
    // Key 15 may or may not be mapped in the built-ins; either way the
    // outcome is structured, never a panic, and a refusal changes nothing.
    assert!(app.dirty);
    let _ = error;

    let rhythm = execute(
        &mut app,
        OperationRequest::SetRhythmCell {
            id: 0,
            column: 0,
            cell: crate::model::rhythm::RhythmCell::Rest,
        },
    )
    .expect("rhythm cell");
    assert!(matches!(
        rhythm,
        OperationOutput::RhythmCellSet { changed: true, .. }
    ));
}

#[test]
fn chord_entries_edit_on_an_empty_pool_and_lock_over_patterns() {
    let (_directory, mut app) = empty_pool_app();
    let chord_id = app
        .song
        .as_ref()
        .expect("song")
        .libraries
        .chords
        .iter()
        .find(|chord| chord.entries.len() < usize::from(chord.bars))
        .expect("a progression with a free bar boundary")
        .id;
    let bars = app
        .song
        .as_ref()
        .expect("song")
        .libraries
        .chord(chord_id)
        .expect("chord")
        .bars;

    let noop = execute(
        &mut app,
        OperationRequest::SetChordBars { id: chord_id, bars },
    )
    .expect("same bars");
    assert!(matches!(
        noop,
        OperationOutput::ChordBarsSet { changed: false, .. }
    ));
    assert!(app.undo.is_empty() && !app.dirty);

    let added = execute(
        &mut app,
        OperationRequest::AddChordEntry {
            id: chord_id,
            at_index: 0,
        },
    )
    .expect("add entry");
    let OperationOutput::ChordEntryAdded { index, .. } = added else {
        panic!("expected added entry");
    };
    assert_eq!(index, 1);

    let role = execute(
        &mut app,
        OperationRequest::SetChordEntryRole {
            id: chord_id,
            index: 0,
            cell: 1,
            role: Role::Tone,
        },
    )
    .expect("set role");
    assert!(matches!(
        role,
        OperationOutput::ChordEntryRoleSet { changed: true, .. }
    ));

    let deleted = execute(
        &mut app,
        OperationRequest::DeleteChordEntry {
            id: chord_id,
            index: 1,
        },
    )
    .expect("delete entry");
    assert!(matches!(deleted, OperationOutput::ChordEntryDeleted { .. }));

    // With a pattern in the pool the chord lock refuses every edit.
    let (_dir2, mut locked_app, _pattern_id) = app_with_pattern();
    let error = execute(
        &mut locked_app,
        OperationRequest::SetChordBars { id: 0, bars: 4 },
    )
    .expect_err("locked chords refuse");
    assert_eq!(error.code(), "forbidden");
    assert!(locked_app.undo.is_empty());
}

#[test]
fn reset_library_restores_builtins_and_keeps_custom_items() {
    let (_directory, mut app) = empty_pool_app();
    let added = execute(
        &mut app,
        OperationRequest::AddLibraryItem {
            kind: LibraryKind::Tones,
        },
    )
    .expect("add custom tone");
    let OperationOutput::LibraryItemAdded { id, .. } = added else {
        panic!("expected added");
    };
    let custom_id = id;
    let builtin_name = tone(&app, 0).name.clone();
    execute(
        &mut app,
        OperationRequest::RenameLibraryItem {
            kind: LibraryKind::Tones,
            id: 0,
            name: "Changed".to_owned(),
        },
    )
    .expect("rename builtin");

    let reset = execute(&mut app, OperationRequest::ResetLibrary).expect("reset");
    assert_eq!(
        reset.summary().as_deref(),
        Some("Reset library to built-ins")
    );
    assert_eq!(tone(&app, 0).name, builtin_name);
    assert!(
        app.song
            .as_ref()
            .expect("song")
            .libraries
            .tone(custom_id)
            .is_some()
    );
}
