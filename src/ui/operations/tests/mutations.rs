//! Document-mutation seam tests: pattern rename/delete undo/dirty semantics,
//! summaries and structured errors.

use super::{app_with_pattern, pattern_name};
use crate::ui::operations::{ConfirmFlags, OperationOutput, OperationRequest, execute};

#[test]
fn renaming_a_pattern_takes_one_undo_snapshot_marks_dirty_and_summarises() {
    let (_directory, mut app, id) = app_with_pattern();
    let previous = pattern_name(&app, id);

    let output = execute(
        &mut app,
        OperationRequest::RenamePattern {
            pattern_id: id,
            name: "Lead".to_owned(),
        },
    )
    .expect("rename succeeds");

    assert_eq!(pattern_name(&app, id), "Lead");
    assert_eq!(app.undo.len(), 1, "one snapshot for one rename");
    assert!(app.dirty);
    let OperationOutput::PatternRenamed {
        previous_name,
        name,
        changed,
        ..
    } = &output
    else {
        panic!("expected a rename result");
    };
    assert_eq!(previous_name, &previous);
    assert_eq!(name, "Lead");
    assert!(changed);
    assert_eq!(
        output.summary().as_deref(),
        Some("Renamed pattern \"Lead\"")
    );
}

#[test]
fn renaming_to_the_same_name_is_a_noop_without_snapshot_or_summary() {
    let (_directory, mut app, id) = app_with_pattern();
    let current = pattern_name(&app, id);

    let output = execute(
        &mut app,
        OperationRequest::RenamePattern {
            pattern_id: id,
            name: current,
        },
    )
    .expect("unchanged rename succeeds");

    let OperationOutput::PatternRenamed { changed, .. } = output else {
        panic!("expected a rename result");
    };
    assert!(!changed);
    assert!(app.undo.is_empty());
    assert!(!app.dirty);
    assert_eq!(output.summary(), None);
}

#[test]
fn renaming_a_missing_pattern_is_not_found_without_side_effects() {
    let (_directory, mut app, _id) = app_with_pattern();

    let error = execute(
        &mut app,
        OperationRequest::RenamePattern {
            pattern_id: 999,
            name: "Lead".to_owned(),
        },
    )
    .expect_err("no such pattern");

    assert_eq!(error.code(), "not_found");
    assert!(app.undo.is_empty());
    assert!(!app.dirty);
}

#[test]
fn renaming_to_an_invalid_name_fails_validation_without_side_effects() {
    let (_directory, mut app, id) = app_with_pattern();
    let before = pattern_name(&app, id);

    let error = execute(
        &mut app,
        OperationRequest::RenamePattern {
            pattern_id: id,
            name: String::new(),
        },
    )
    .expect_err("empty name");

    assert_eq!(error.code(), "validation_failed");
    assert_eq!(pattern_name(&app, id), before);
    assert!(app.undo.is_empty());
    assert!(!app.dirty);
}

#[test]
fn deleting_an_unreferenced_pattern_needs_no_confirm_flag() {
    let (_directory, mut app, id) = app_with_pattern();
    let name = pattern_name(&app, id);

    let output = execute(
        &mut app,
        OperationRequest::DeletePattern {
            pattern_id: id,
            flags: ConfirmFlags::none(),
        },
    )
    .expect("unreferenced delete succeeds");

    assert!(
        app.song
            .as_ref()
            .is_some_and(|song| song.pattern(id).is_none())
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert_eq!(
        output.summary(),
        Some(format!("Deleted pattern \"{name}\""))
    );
}

#[test]
fn deleting_a_referenced_pattern_without_confirm_changes_nothing() {
    let (_directory, mut app, id) = app_with_pattern();
    let name = pattern_name(&app, id);
    app.song
        .as_mut()
        .expect("song")
        .arrangement
        .clone_from(&vec![id, id]);

    let error = execute(
        &mut app,
        OperationRequest::DeletePattern {
            pattern_id: id,
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("referenced delete requires confirmation");

    assert_eq!(error.code(), "confirmation_needed");
    assert_eq!(pattern_name(&app, id), name);
    assert_eq!(app.song.as_ref().expect("song").arrangement.len(), 2);
    assert!(app.undo.is_empty());
    assert!(!app.dirty);
}

#[test]
fn deleting_a_referenced_pattern_with_confirm_removes_its_slots() {
    let (_directory, mut app, id) = app_with_pattern();
    app.song
        .as_mut()
        .expect("song")
        .arrangement
        .clone_from(&vec![id, id]);
    let name = pattern_name(&app, id);

    let output = execute(
        &mut app,
        OperationRequest::DeletePattern {
            pattern_id: id,
            flags: ConfirmFlags::confirmed(),
        },
    )
    .expect("confirmed delete succeeds");

    let OperationOutput::PatternDeleted { removed_slots, .. } = &output else {
        panic!("expected a delete result");
    };
    assert_eq!(*removed_slots, 2);
    assert!(app.song.as_ref().expect("song").arrangement.is_empty());
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert_eq!(
        output.summary(),
        Some(format!(
            "Deleted pattern \"{name}\" (2 arrangement slot(s))"
        ))
    );
}

#[test]
fn deleting_a_missing_pattern_is_not_found_without_side_effects() {
    let (_directory, mut app, _id) = app_with_pattern();

    let error = execute(
        &mut app,
        OperationRequest::DeletePattern {
            pattern_id: 999,
            flags: ConfirmFlags::confirmed(),
        },
    )
    .expect_err("no such pattern");

    assert_eq!(error.code(), "not_found");
    assert!(app.undo.is_empty());
    assert!(!app.dirty);
}
