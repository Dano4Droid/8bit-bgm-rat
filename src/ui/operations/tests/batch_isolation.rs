//! `apply_ops` isolation at the operation seam: the transaction sees the live
//! app's shared built-in library, and a failing entry discards it untouched.

use std::rc::Rc;

use super::super::{OperationRequest, execute};
use super::batch_support::{BatchApp, batch_app, run, song};
use crate::ui::operations::LibraryKind;

#[test]
fn transaction_reads_the_live_built_in_library() {
    let BatchApp { mut app, .. } = batch_app();
    let mut custom = app.builtin.as_ref().clone();
    custom.tones[0].name = "Custom Builtin".to_owned();
    app.builtin = Rc::new(custom);
    app.song.as_mut().expect("song").libraries.tones[0].name = "Edited".to_owned();
    let before = app.song.clone();

    run(&mut app, vec![OperationRequest::ResetLibrary]).expect("batch resets the library");

    assert_eq!(
        song(&app).libraries.tones[0].name,
        "Custom Builtin",
        "the transaction restored from the live built-in library"
    );
    assert_eq!(app.undo.len(), 1);
    assert_eq!(app.undo[0], before.expect("song"));
}

#[test]
fn failing_batch_after_a_change_leaves_the_live_song_untouched() {
    let BatchApp { mut app, id, .. } = batch_app();
    let before = app.song.clone();
    let error = execute(
        &mut app,
        OperationRequest::ApplyOps {
            ops: vec![
                OperationRequest::AddLibraryItem {
                    kind: LibraryKind::Tones,
                },
                OperationRequest::RenamePattern {
                    pattern_id: id,
                    name: String::new(),
                },
            ],
        },
    )
    .expect_err("empty name refused");

    assert_eq!(error.code(), "validation_failed");
    assert_eq!(app.song, before, "live song untouched");
    assert!(app.undo.is_empty(), "no snapshot");
    assert!(!app.dirty, "dirty flag untouched");
}
