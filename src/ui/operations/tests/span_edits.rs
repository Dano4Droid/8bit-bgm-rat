//! Chord-span edits (ticket 05): grow/replace/delete semantics, the
//! step-0 refusal, input validation and the editor-session snapshot rule.

use super::app_with_pattern;
use crate::model::chord::{ChordMask, ChordSpan};
use crate::ui::operations::{OperationOutput, OperationRequest, execute};

fn mask(text: &str) -> ChordMask {
    ChordMask::parse(text).expect("mask")
}

#[test]
fn chord_spans_grow_replace_and_delete_with_ui_semantics() {
    let (_directory, mut app, id) = app_with_pattern();
    let first = mask("209019030909");
    let second = mask("901093090920");

    // An empty pattern grows only its step-0 span, whatever loc was asked for.
    let output = execute(
        &mut app,
        OperationRequest::SetChordSpan {
            pattern_id: id,
            loc: 8,
            notes: first,
            base: Some(0),
        },
    )
    .expect("empty-pattern span succeeds");
    let OperationOutput::ChordSpanSet {
        loc,
        updated,
        changed,
        ..
    } = &output
    else {
        panic!("expected a span result, got {output:?}");
    };
    assert_eq!((*loc, *updated, *changed), (0, false, true));
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert_eq!(
        app.song
            .as_ref()
            .expect("song")
            .pattern(id)
            .expect("pattern")
            .chord_spans,
        vec![ChordSpan {
            loc: 0,
            notes: first,
            base: Some(0)
        }]
    );

    // Writing the stored mask/base again is a no-op.
    let output = execute(
        &mut app,
        OperationRequest::SetChordSpan {
            pattern_id: id,
            loc: 0,
            notes: first,
            base: Some(0),
        },
    )
    .expect("unchanged span succeeds");
    assert_eq!(output.summary(), None);
    assert_eq!(app.undo.len(), 1);

    execute(
        &mut app,
        OperationRequest::SetChordSpan {
            pattern_id: id,
            loc: 8,
            notes: second,
            base: None,
        },
    )
    .expect("second span succeeds");
    let output = execute(
        &mut app,
        OperationRequest::SetChordSpan {
            pattern_id: id,
            loc: 8,
            notes: first,
            base: None,
        },
    )
    .expect("span replace succeeds");
    let OperationOutput::ChordSpanSet { updated, .. } = &output else {
        panic!("expected a span result");
    };
    assert!(updated, "replacing a stored span reports updated");
    let locs: Vec<u8> = app
        .song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern")
        .chord_spans
        .iter()
        .map(|span| span.loc)
        .collect();
    assert_eq!(locs, [0, 8], "spans stay sorted by loc");

    // The step-0 span is refused while other spans remain.
    let error = execute(
        &mut app,
        OperationRequest::DeleteChordSpan {
            pattern_id: id,
            loc: 0,
        },
    )
    .expect_err("step-0 span refuses");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(error.message(), "cannot delete the step-0 span");

    execute(
        &mut app,
        OperationRequest::DeleteChordSpan {
            pattern_id: id,
            loc: 8,
        },
    )
    .expect("second span deletes");
    // Now the step-0 span is the sole span and may be deleted.
    let output = execute(
        &mut app,
        OperationRequest::DeleteChordSpan {
            pattern_id: id,
            loc: 0,
        },
    )
    .expect("sole span deletes");
    assert!(output.summary().is_some());
    assert!(
        app.song
            .as_ref()
            .expect("song")
            .pattern(id)
            .expect("pattern")
            .chord_spans
            .is_empty()
    );

    let error = execute(
        &mut app,
        OperationRequest::DeleteChordSpan {
            pattern_id: id,
            loc: 4,
        },
    )
    .expect_err("missing span refuses");
    assert_eq!(error.code(), "not_found");
}

#[test]
fn chord_span_inputs_are_validated_before_any_snapshot() {
    let (_directory, mut app, id) = app_with_pattern();

    for (loc, notes, base, why) in [
        (16, mask("209019030909"), None, "loc past step 15"),
        (
            0,
            mask("209019030909"),
            Some(2),
            "base on an extension cell",
        ),
    ] {
        let error = execute(
            &mut app,
            OperationRequest::SetChordSpan {
                pattern_id: id,
                loc,
                notes,
                base,
            },
        )
        .expect_err(why);
        assert_eq!(error.code(), "validation_failed", "{why}");
    }
    assert!(app.undo.is_empty() && !app.dirty);
}

#[test]
fn span_session_applies_share_the_sessions_single_snapshot() {
    use super::super::context_ops;
    let (_directory, mut app, id) = app_with_pattern();
    // The tracker span editor pushes once per session (handler-owned); the
    // session applies below must never push again.
    app.push_undo();

    context_ops::set_chord_span_session(&mut app, id, 0, mask("209019030909"), None)
        .expect("session write succeeds");
    context_ops::set_chord_span_session(&mut app, id, 8, mask("901093090920"), None)
        .expect("second session write succeeds");
    context_ops::delete_chord_span_session(&mut app, id, 8).expect("session delete succeeds");

    assert_eq!(app.undo.len(), 1, "one snapshot for the whole session");
    assert!(app.dirty);
}
