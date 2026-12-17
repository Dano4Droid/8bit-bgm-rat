//! Ticket 02: bulk `create_chord_progression` at the operation seam.
//!
//! One atomic call creates a whole progression (mask entries and
//! earlier-entry repeats) under the auto-allocated next id, with one
//! snapshot and one dirty mark; lock and validation refusals create
//! nothing.

use super::app_with_pattern;
use super::generator_tests::empty_pool_app;
use crate::model::chord::{ChordEntry, ChordMask};
use crate::ui::App;
use crate::ui::library::LOCKED_MESSAGE;
use crate::ui::operations::{
    LibraryKind, OperationClass, OperationOutput, OperationRequest, execute,
};

fn mask(text: &str) -> ChordMask {
    ChordMask::parse(text).expect("literal mask parses")
}

fn notes_entry(loc: u16, text: &str) -> ChordEntry {
    ChordEntry::notes(loc, mask(text), None)
}

fn create(name: &str, bars: u16, entries: Vec<ChordEntry>) -> OperationRequest {
    OperationRequest::CreateChordProgression {
        name: name.to_owned(),
        bars,
        entries,
    }
}

fn chords_len(app: &App) -> usize {
    app.song.as_ref().expect("song").libraries.chords.len()
}

fn next_chord_id(app: &App) -> u32 {
    let floor = app.builtin.chords.len().saturating_sub(1) as u32;
    let current = app
        .song
        .as_ref()
        .expect("song")
        .libraries
        .chords
        .iter()
        .map(|chord| chord.id)
        .max()
        .unwrap_or(floor);
    current.max(floor) + 1
}

#[test]
fn create_request_is_a_named_document_mutation() {
    let request = create("Custom", 1, vec![notes_entry(0, "209019030909")]);
    assert_eq!(request.classification(), OperationClass::DocumentMutation);
    assert_eq!(request.name(), "create_chord_progression");
}

#[test]
fn mask_only_progression_creates_atomically_with_auto_id_one_snapshot_and_dirty() {
    let (_directory, mut app) = empty_pool_app();
    let before_len = chords_len(&app);
    let expected_id = next_chord_id(&app);
    let entries = vec![
        notes_entry(0, "209019030909"),
        notes_entry(16, "212300000000"),
    ];

    let output = execute(&mut app, create("Custom", 4, entries.clone())).expect("create");
    let OperationOutput::LibraryItemAdded {
        kind,
        id,
        name,
        index,
    } = &output
    else {
        panic!("expected library-item-added result, got {output:?}");
    };
    assert_eq!(*kind, LibraryKind::Chords);
    assert_eq!(*id, expected_id);
    assert_eq!(name, "Custom");
    assert_eq!(*index, before_len, "appended at the end of the library");
    assert_eq!(
        output.summary().as_deref(),
        Some("Added chord progression \"Custom\"")
    );

    let stored = app
        .song
        .as_ref()
        .expect("song")
        .libraries
        .chord(expected_id)
        .expect("created progression");
    assert_eq!(stored.name, "Custom");
    assert_eq!(stored.bars, 4);
    assert_eq!(stored.entries, entries);
    assert_eq!(chords_len(&app), before_len + 1);
    assert_eq!(app.undo.len(), 1, "exactly one snapshot");
    assert!(app.dirty);
}

#[test]
fn repeat_entries_matching_whole_bar_spans_are_created_in_one_call() {
    let (_directory, mut app) = empty_pool_app();
    let before_len = chords_len(&app);
    let expected_id = next_chord_id(&app);
    let entries = vec![
        notes_entry(0, "209019030909"),
        ChordEntry::repeat(16, 0),
        notes_entry(32, "212300000000"),
    ];

    let output = execute(&mut app, create("Repeat", 3, entries.clone())).expect("create");
    let OperationOutput::LibraryItemAdded { id, index, .. } = &output else {
        panic!("expected library-item-added result");
    };
    assert_eq!(*id, expected_id);
    assert_eq!(*index, before_len, "appended at the end of the library");
    assert_eq!(
        app.song
            .as_ref()
            .expect("song")
            .libraries
            .chord(expected_id)
            .expect("created progression")
            .entries,
        entries
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
}

#[test]
fn any_name_is_accepted_including_empty_and_duplicates() {
    let (_directory, mut app) = empty_pool_app();
    let first_id = next_chord_id(&app);
    let first = execute(
        &mut app,
        create("", 1, vec![notes_entry(0, "209019030909")]),
    )
    .expect("empty name");
    let OperationOutput::LibraryItemAdded { id, name, .. } = &first else {
        panic!("expected library-item-added result");
    };
    assert_eq!(*id, first_id);
    assert_eq!(name, "");
    assert_eq!(
        first.summary().as_deref(),
        Some("Added chord progression \"\"")
    );

    let second_id = next_chord_id(&app);
    let second = execute(
        &mut app,
        create("", 1, vec![notes_entry(0, "109039090209")]),
    )
    .expect("duplicate empty name");
    let OperationOutput::LibraryItemAdded { id, .. } = &second else {
        panic!("expected library-item-added result");
    };
    assert_eq!(*id, second_id, "ids keep advancing");
    assert_eq!(app.undo.len(), 2);
    assert!(app.dirty);
}

#[test]
fn one_undo_restores_the_chord_library_before_the_create() {
    let (_directory, mut app) = empty_pool_app();
    let before = app.song.as_ref().expect("song").libraries.chords.clone();
    execute(
        &mut app,
        create("Undoable", 2, vec![notes_entry(0, "209019030909")]),
    )
    .expect("create");
    assert_ne!(app.song.as_ref().expect("song").libraries.chords, before);
    app.undo();
    assert_eq!(app.song.as_ref().expect("song").libraries.chords, before);
}

#[test]
fn locked_pool_refuses_before_any_progression_validation() {
    let (_directory, mut app, _pattern_id) = app_with_pattern();
    let before_len = chords_len(&app);
    let requests = [
        create("Valid", 2, vec![notes_entry(0, "209019030909")]),
        create("Bad bars", 0, vec![notes_entry(0, "209019030909")]),
        create("Empty", 2, Vec::new()),
        create("No tone", 1, vec![notes_entry(0, "200909000000")]),
        create(
            "Bad repeat",
            2,
            vec![notes_entry(0, "209019030909"), ChordEntry::repeat(16, 1)],
        ),
    ];

    for request in requests {
        let error = execute(&mut app, request).expect_err("locked");
        assert_eq!(error.code(), "forbidden");
        assert_eq!(error.message(), LOCKED_MESSAGE);
    }
    assert_eq!(chords_len(&app), before_len);
    assert!(app.undo.is_empty());
    assert!(!app.dirty);
}

#[test]
fn operation_validation_refuses_with_bars_or_entry_index_and_creates_nothing() {
    let (_directory, mut app) = empty_pool_app();
    let cases = [
        (
            create("bars zero", 0, vec![notes_entry(0, "209019030909")]),
            vec!["bars", "1..=256"],
        ),
        (
            create("bars high", 257, vec![notes_entry(0, "209019030909")]),
            vec!["bars", "1..=256"],
        ),
        (
            create("empty entries", 2, Vec::new()),
            vec!["entries", "at least one"],
        ),
        (
            create(
                "duplicate loc",
                2,
                vec![
                    notes_entry(16, "209019030909"),
                    notes_entry(16, "209019030909"),
                ],
            ),
            vec!["entry 1", "loc 16", "greater than"],
        ),
        (
            create(
                "descending loc",
                2,
                vec![
                    notes_entry(32, "209019030909"),
                    notes_entry(16, "209019030909"),
                ],
            ),
            vec!["entry 1", "loc 16", "greater than"],
        ),
        (
            create("loc outside", 1, vec![notes_entry(16, "209019030909")]),
            vec!["entry 0", "loc 16", "outside"],
        ),
        (
            create(
                "no required or tone",
                1,
                vec![notes_entry(0, "200909000000")],
            ),
            vec!["entry 0", "no 1 or 3 cell"],
        ),
        (
            create(
                "repeat at self",
                2,
                vec![notes_entry(0, "209019030909"), ChordEntry::repeat(16, 1)],
            ),
            vec!["entry 1", "repeat target 1", "earlier"],
        ),
        (
            create(
                "repeat past end",
                2,
                vec![notes_entry(0, "209019030909"), ChordEntry::repeat(16, 9)],
            ),
            vec!["entry 1", "repeat target 9", "earlier"],
        ),
        (
            create(
                "repeat span mismatch",
                4,
                vec![
                    notes_entry(0, "209019030909"),
                    ChordEntry::repeat(16, 0),
                    notes_entry(48, "209019030909"),
                ],
            ),
            vec!["entry 1", "repeat target 0", "whole-bar span"],
        ),
        (
            create(
                "repeat not whole bar",
                3,
                vec![
                    notes_entry(4, "209019030909"),
                    ChordEntry::repeat(20, 0),
                    notes_entry(36, "209019030909"),
                ],
            ),
            vec!["entry 1", "repeat target 0", "whole-bar span"],
        ),
    ];

    for (request, needles) in cases {
        let before_len = chords_len(&app);
        let error = execute(&mut app, request).expect_err("validation refuse");
        assert_eq!(error.code(), "validation_failed");
        let message = error.message();
        for needle in needles {
            assert!(
                message.contains(needle),
                "{message:?} must contain {needle:?}"
            );
        }
        assert_eq!(chords_len(&app), before_len, "failure creates nothing");
        assert!(app.undo.is_empty(), "failure takes no snapshot");
        assert!(!app.dirty, "failure never marks dirty");
    }
}
