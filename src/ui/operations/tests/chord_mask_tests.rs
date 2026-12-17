//! Whole-mask chord entry edits (ticket 03) at the operation seam:
//! one atomic mask replacement with the per-cell role operation's
//! lock and refusal order, one snapshot on change, and a reported
//! no-op for an identical mask.

use super::app_with_pattern;
use super::generator_tests::empty_pool_app;
use crate::model::chord::{ChordEntry, ChordMask};
use crate::ui::App;
use crate::ui::operations::{OperationOutput, OperationRequest, execute};

fn mask(text: &str) -> ChordMask {
    ChordMask::parse(text).expect("literal mask parses")
}

fn entry(app: &App, id: u32, index: usize) -> ChordEntry {
    app.song
        .as_ref()
        .expect("song")
        .libraries
        .chord(id)
        .expect("chord")
        .entries[index]
        .clone()
}

fn first_notes_entry(app: &App) -> (u32, usize) {
    let song = app.song.as_ref().expect("song");
    for chord in &song.libraries.chords {
        for (index, candidate) in chord.entries.iter().enumerate() {
            if candidate.notes.is_some() {
                return (chord.id, index);
            }
        }
    }
    panic!("a progression with a notes entry");
}

/// Pin the entry's base directly so the test does not depend on which
/// base (if any) the built-in progression carries.
fn set_entry_base(app: &mut App, id: u32, index: usize, base: Option<u8>) {
    app.song
        .as_mut()
        .expect("song")
        .libraries
        .chords
        .iter_mut()
        .find(|chord| chord.id == id)
        .expect("chord")
        .entries[index]
        .base = base;
}

fn request(id: u32, index: usize, notes: &str) -> OperationRequest {
    OperationRequest::SetChordEntryMask {
        id,
        index,
        notes: mask(notes),
    }
}

#[test]
fn whole_mask_applies_with_one_snapshot_dirty_and_undo_restores() {
    let (_directory, mut app) = empty_pool_app();
    let (id, index) = first_notes_entry(&app);
    set_entry_base(&mut app, id, index, None);
    let prior = entry(&app, id, index).notes.expect("notes mask");
    let target = ["109039090209", "209019030909"]
        .into_iter()
        .map(mask)
        .find(|candidate| *candidate != prior)
        .expect("a different target mask");
    let name = app
        .song
        .as_ref()
        .expect("song")
        .libraries
        .chord(id)
        .expect("chord")
        .name
        .clone();

    let output = execute(&mut app, request(id, index, &target.as_string())).expect("apply mask");
    assert!(matches!(
        output,
        OperationOutput::ChordEntryMaskSet { changed: true, .. }
    ));
    assert_eq!(
        output.summary().as_deref(),
        Some(format!("Set mask of entry {index} in chord progression \"{name}\"").as_str())
    );
    assert_eq!(entry(&app, id, index).notes, Some(target));
    assert_eq!(app.undo.len(), 1, "exactly one snapshot");
    assert!(app.dirty);

    app.undo();
    assert_eq!(
        entry(&app, id, index).notes,
        Some(prior),
        "one undo restores the prior mask"
    );
    assert!(app.undo.is_empty());
}

#[test]
fn identical_mask_is_a_reported_noop_without_snapshot_or_dirty() {
    let (_directory, mut app) = empty_pool_app();
    let (id, index) = first_notes_entry(&app);
    let current = entry(&app, id, index).notes.expect("notes mask");

    let output = execute(&mut app, request(id, index, &current.as_string())).expect("identical");
    assert!(matches!(
        output,
        OperationOutput::ChordEntryMaskSet { changed: false, .. }
    ));
    assert_eq!(output.summary(), None);
    assert_eq!(entry(&app, id, index).notes, Some(current));
    assert!(app.undo.is_empty() && !app.dirty);
}

#[test]
fn repeat_entry_is_refused_with_the_role_operations_message() {
    let (_directory, mut app) = empty_pool_app();
    let (id, index) = {
        let song = app.song.as_ref().expect("song");
        song.libraries
            .chords
            .iter()
            .find_map(|chord| {
                chord
                    .entries
                    .iter()
                    .position(|entry| entry.repeat.is_some())
                    .map(|index| (chord.id, index))
            })
            .expect("a progression with a repeat entry")
    };

    let error = execute(&mut app, request(id, index, "109039090209")).expect_err("repeat refused");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(error.message(), format!("entry {index} has no notes mask"));
    assert_eq!(entry(&app, id, index).notes, None);
    assert!(app.undo.is_empty() && !app.dirty);
}

#[test]
fn explicit_base_mismatch_is_refused_unchanged() {
    let (_directory, mut app) = empty_pool_app();
    let (id, index) = first_notes_entry(&app);
    // Base 0 must fit the current mask for the fixture to be valid;
    // pin cell 0 to a required tone (also keeps a required/tone cell).
    let mut current = entry(&app, id, index)
        .notes
        .expect("notes mask")
        .as_string();
    current.replace_range(..1, "1");
    let pinned = mask(&current);
    app.song
        .as_mut()
        .expect("song")
        .libraries
        .chords
        .iter_mut()
        .find(|chord| chord.id == id)
        .expect("chord")
        .entries[index]
        .notes = Some(pinned);
    set_entry_base(&mut app, id, index, Some(0));

    // Cell 0 is unused in the new mask, so base 0 cannot fit it.
    let error = execute(&mut app, request(id, index, "010300000000")).expect_err("base refused");
    assert_eq!(error.code(), "validation_failed");
    let refused = entry(&app, id, index);
    assert_eq!(refused.notes, Some(pinned), "mask unchanged");
    assert_eq!(refused.base, Some(0), "base never cleared or rewritten");
    assert!(app.undo.is_empty() && !app.dirty);
}

#[test]
fn locked_pool_refuses_before_id_and_index() {
    let (_directory, mut app, _pattern_id) = app_with_pattern();
    let (id, index) = first_notes_entry(&app);

    let error = execute(&mut app, request(id, index, "109039090209")).expect_err("locked");
    assert_eq!(error.code(), "forbidden");
    assert!(!app.dirty);

    let error = execute(&mut app, request(999_999, index, "109039090209")).expect_err("locked");
    assert_eq!(error.code(), "forbidden", "lock precedes the id check");
}

#[test]
fn mask_without_required_or_tone_is_rejected_unchanged() {
    let (_directory, mut app) = empty_pool_app();
    let (id, index) = first_notes_entry(&app);
    set_entry_base(&mut app, id, index, None);
    let prior = entry(&app, id, index).notes;

    // Root and extension cells only: no `1` or `3` cell.
    let error = execute(&mut app, request(id, index, "200909000000")).expect_err("no tone");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(entry(&app, id, index).notes, prior);
    assert!(app.undo.is_empty() && !app.dirty);
}

#[test]
fn multi_root_mask_is_accepted_as_given() {
    let (_directory, mut app) = empty_pool_app();
    let (id, index) = first_notes_entry(&app);
    set_entry_base(&mut app, id, index, None);

    let output = execute(&mut app, request(id, index, "212300000000")).expect("multi-root");
    assert!(matches!(
        output,
        OperationOutput::ChordEntryMaskSet { changed: true, .. }
    ));
    assert_eq!(
        entry(&app, id, index).notes,
        Some(mask("212300000000")),
        "two root cells applied verbatim"
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
}

#[test]
fn unknown_id_and_out_of_range_index_change_nothing() {
    let (_directory, mut app) = empty_pool_app();
    let (id, _index) = first_notes_entry(&app);

    let error = execute(&mut app, request(999_999, 0, "109039090209")).expect_err("unknown id");
    assert_eq!(error.code(), "not_found");

    let error = execute(&mut app, request(id, 999, "109039090209")).expect_err("bad index");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(error.message(), "entry index 999 is out of range");
    assert!(app.undo.is_empty() && !app.dirty);
}
