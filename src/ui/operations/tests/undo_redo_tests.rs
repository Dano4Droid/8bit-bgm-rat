//! API undo/redo (`undo`/`redo`, ticket 06) at the operation seam: whole-song
//! restore semantics inherited from the GUI stacks, explicit refusals with
//! zero side effects (guards run here, before the GUI methods that clear
//! tracker spans), redo invalidation, and dirty-after-restore.

use super::app_with_pattern;
use crate::model::song::Song;
use crate::ui::App;
use crate::ui::operations::{AppOutput, OperationOutput, OperationRequest, execute};
use crate::ui::playback::PlaybackKind;
use crate::ui::tracker::{SpanEditor, SpanFocus};

fn song(app: &App) -> Song {
    app.song.as_ref().expect("song").clone()
}

fn set_title(app: &mut App, title: &str) {
    execute(
        app,
        OperationRequest::SetSongMetadata {
            title: Some(title.to_owned()),
            author: None,
            notes: None,
        },
    )
    .expect("metadata mutation");
}

/// Open the tracker with its span editor up, the state a refused API
/// undo/redo must leave exactly as it found it.
fn tracker_with_spans(app: &mut App, pattern_id: crate::model::ids::PatternId) {
    crate::ui::tracker::open(app, pattern_id, None);
    app.tracker.as_mut().expect("tracker").spans = Some(SpanEditor {
        focus: SpanFocus::Chord,
        highlight: 0,
        scroll: 0,
        chord_index: 0,
        entry: 0,
        step: 0,
        pushed: false,
    });
}

fn spans_open(app: &App) -> bool {
    app.tracker
        .as_ref()
        .is_some_and(|tracker| tracker.spans.is_some())
}

#[test]
fn undo_redo_round_trip_and_multi_step_walk_restore_documents_verbatim() {
    let (_directory, mut app, _pattern_id) = app_with_pattern();
    let baseline = song(&app);
    set_title(&mut app, "One");
    let one = song(&app);
    set_title(&mut app, "Two");
    let two = song(&app);

    let output = execute(&mut app, OperationRequest::Undo).expect("undo");
    assert_eq!(output, OperationOutput::App(AppOutput::UndoPerformed));
    assert_eq!(output.summary(), None, "undo records no history summary");
    assert_eq!(song(&app), one, "first undo restores the prior document");

    execute(&mut app, OperationRequest::Undo).expect("undo again");
    assert_eq!(song(&app), baseline, "second undo reaches the baseline");

    let error = execute(&mut app, OperationRequest::Undo).expect_err("stack exhausted");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(error.message(), "nothing to undo");
    assert_eq!(song(&app), baseline, "the refusal changed nothing");

    let output = execute(&mut app, OperationRequest::Redo).expect("redo");
    assert_eq!(output, OperationOutput::App(AppOutput::RedoPerformed));
    assert_eq!(output.summary(), None, "redo records no history summary");
    assert_eq!(song(&app), one, "first redo reapplies one step");

    execute(&mut app, OperationRequest::Redo).expect("redo again");
    assert_eq!(song(&app), two, "second redo reapplies the last step");

    let error = execute(&mut app, OperationRequest::Redo).expect_err("redo exhausted");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(error.message(), "nothing to redo");
    assert_eq!(song(&app), two, "the refusal changed nothing");
}

#[test]
fn empty_stacks_refuse_without_touching_the_document_tracker_or_stacks() {
    let (_directory, mut app, pattern_id) = app_with_pattern();
    tracker_with_spans(&mut app, pattern_id);
    let before = song(&app);

    let error = execute(&mut app, OperationRequest::Undo).expect_err("nothing to undo");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(error.message(), "nothing to undo");

    let error = execute(&mut app, OperationRequest::Redo).expect_err("nothing to redo");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(error.message(), "nothing to redo");

    assert_eq!(song(&app), before);
    assert!(!app.dirty, "refusals never mark dirty");
    assert!(app.undo.is_empty() && app.redo.is_empty());
    assert!(spans_open(&app), "refusals never clear tracker spans");
}

#[test]
fn playing_refusal_leaves_the_document_and_tracker_untouched() {
    let (_directory, mut app, pattern_id) = app_with_pattern();
    // Arrangement slot first, so the baseline snapshot undo restores
    // still has something to play.
    app.song
        .as_mut()
        .expect("song")
        .arrangement
        .push(pattern_id);
    set_title(&mut app, "One");
    tracker_with_spans(&mut app, pattern_id);
    execute(&mut app, OperationRequest::StartSongPlayback).expect("playback starts");
    assert!(app.is_playing() && app.playing == PlaybackKind::Song);
    let before = song(&app);
    let dirty_before = app.dirty;

    let error = execute(&mut app, OperationRequest::Undo).expect_err("undo while playing");
    assert_eq!(error.code(), "validation_failed");
    assert!(
        error.message().contains("playback"),
        "the refusal names playback: {}",
        error.message()
    );
    assert_eq!(song(&app), before, "the document is untouched");
    assert_eq!(app.undo.len(), 1, "the snapshot was not popped");
    assert!(app.redo.is_empty());
    assert_eq!(app.dirty, dirty_before);
    assert!(
        spans_open(&app),
        "the GUI path clears spans before its playing check; the API guard must not"
    );

    // The same guard covers redo, with its snapshot left in place.
    execute(&mut app, OperationRequest::StopPlayback).expect("playback stops");
    assert!(!app.is_playing());
    execute(&mut app, OperationRequest::Undo).expect("undo once stopped");
    tracker_with_spans(&mut app, pattern_id);
    execute(&mut app, OperationRequest::StartSongPlayback).expect("playback restarts");
    assert!(app.is_playing());
    let before = song(&app);

    let error = execute(&mut app, OperationRequest::Redo).expect_err("redo while playing");
    assert_eq!(error.code(), "validation_failed");
    assert!(
        error.message().contains("playback"),
        "the refusal names playback: {}",
        error.message()
    );
    assert_eq!(song(&app), before, "the document is untouched");
    assert_eq!(app.redo.len(), 1, "the redo snapshot was not popped");
    assert!(spans_open(&app), "tracker spans survive the refused redo");
}

#[test]
fn a_new_mutation_after_undo_invalidates_redo() {
    let (_directory, mut app, _pattern_id) = app_with_pattern();
    set_title(&mut app, "One");
    execute(&mut app, OperationRequest::Undo).expect("undo");
    set_title(&mut app, "Three");
    let three = song(&app);

    let error = execute(&mut app, OperationRequest::Redo).expect_err("redo was cleared");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(error.message(), "nothing to redo");
    assert_eq!(song(&app), three, "the refused redo changed nothing");
}

#[test]
fn restore_always_marks_the_song_dirty() {
    let (_directory, mut app, _pattern_id) = app_with_pattern();
    set_title(&mut app, "One");
    app.dirty = false; // as if the mutated song had just been saved

    execute(&mut app, OperationRequest::Undo).expect("undo");
    assert!(
        app.dirty,
        "undo restores dirty even onto the saved document"
    );

    app.dirty = false;
    execute(&mut app, OperationRequest::Redo).expect("redo");
    assert!(app.dirty, "redo restores dirty");
}
