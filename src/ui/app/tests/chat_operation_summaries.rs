//! Operation summaries (ticket 10) at the app seam: API-originated
//! mutations executed during an active chat run append exactly one
//! operation-layer summary to the bound song's sidecar; UI-originated
//! edits, undo/redo, reads, app-state operations, no-op sets, refused
//! calls and calls outside a run never record. `execute_from_api` is
//! the entry point the API drain calls; `execute` is the UI handlers'
//! entry point. The scripted fake runner stands in for the agent, so
//! the app remains the only writer. Active-changing file-operation
//! ordering lives in [`super::chat_operation_summaries_files`]; shared
//! chat helpers live in [`super::chat_history`].

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::chat_history::{
    discard, emit, file_entries, frame_text, memory_history, run, saved_app, send, send_and_finish,
    sidecar_path,
};
use super::press_with;
use crate::ui::App;
use crate::ui::chat::runner::ChatEvent;
use crate::ui::chat::state::HistoryKind;
use crate::ui::operations::{
    ConfirmFlags, OperationOutput, OperationRequest, execute, execute_from_api,
};

pub(super) fn api(app: &mut App, request: OperationRequest) -> OperationOutput {
    execute_from_api(app, request).expect("api operation succeeds")
}

fn metadata(title: &str) -> OperationRequest {
    OperationRequest::SetSongMetadata {
        title: Some(title.to_owned()),
        author: None,
        notes: None,
    }
}

fn song_title(app: &App) -> &str {
    &app.song.as_ref().expect("song").metadata.title
}

/// Give the song one pattern in one arrangement slot through the UI
/// entry point, so playback/export have something to act on. None of
/// this setup may be recorded.
fn seed_one_slot(app: &mut App) {
    let created = execute(
        app,
        OperationRequest::NewPattern {
            name: Some("Lead".to_owned()),
        },
    )
    .expect("pattern created");
    let OperationOutput::PatternCreated { pattern_id, .. } = created else {
        panic!("expected PatternCreated, got {created:?}");
    };
    run(
        app,
        OperationRequest::InsertArrangementReference {
            pattern_id,
            slot: 0,
        },
    );
}

/// The (kind, text) pairs one prompt + operation(s) should leave behind.
pub(super) fn prompt_op(prompt: &str, operations: &[&str]) -> Vec<(HistoryKind, String)> {
    let mut entries = vec![(HistoryKind::Prompt, prompt.to_owned())];
    entries.extend(
        operations
            .iter()
            .map(|summary| (HistoryKind::Operation, (*summary).to_owned())),
    );
    entries
}

/// The same pairs in on-disk sidecar shape.
pub(super) fn file_prompt_op(prompt: &str, operations: &[&str]) -> Vec<(String, String)> {
    prompt_op(prompt, operations)
        .iter()
        .map(|(kind, text)| (kind.name().to_owned(), text.clone()))
        .collect()
}

#[test]
fn api_document_mutation_during_a_run_records_one_summary() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    send(&mut app, "rename the song");

    api(&mut app, metadata("AI Title"));

    assert_eq!(song_title(&app), "AI Title", "the mutation applied");
    let expected = prompt_op("rename the song", &["Updated song metadata"]);
    assert_eq!(memory_history(&app), expected, "recorded exactly once");
    assert_eq!(
        file_entries(&directory, "Alpha"),
        file_prompt_op("rename the song", &["Updated song metadata"])
    );
    assert!(
        frame_text(&mut app).contains("Updated song metadata"),
        "the summary is reflected in the live transcript"
    );
}

#[test]
fn summaries_interleave_with_prompts_and_replies_in_execution_order() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send(&mut app, "first");

    api(&mut app, metadata("AI Title"));
    emit(
        &handle,
        ChatEvent::MessageEnd {
            text: "first reply".into(),
        },
    );
    let _ = frame_text(&mut app);
    api(&mut app, OperationRequest::SaveSong);
    emit(
        &handle,
        ChatEvent::MessageEnd {
            text: "second reply".into(),
        },
    );
    let _ = frame_text(&mut app);

    let expected: Vec<(String, String)> = [
        ("prompt", "first"),
        ("operation", "Updated song metadata"),
        ("reply", "first reply"),
        ("operation", "Saved song \"Alpha\""),
        ("reply", "second reply"),
    ]
    .iter()
    .map(|(kind, text)| ((*kind).to_owned(), (*text).to_owned()))
    .collect();
    assert_eq!(file_entries(&directory, "Alpha"), expected);
}

#[test]
fn ui_originated_mutation_during_a_run_records_nothing() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    send(&mut app, "edit it");

    // The UI handlers' entry point, even while a run is active.
    run(&mut app, metadata("Manual Title"));

    assert_eq!(song_title(&app), "Manual Title", "the edit applied");
    assert_eq!(
        memory_history(&app),
        prompt_op("edit it", &[]),
        "manual edits never pollute AI history"
    );
    assert_eq!(
        file_entries(&directory, "Alpha"),
        file_prompt_op("edit it", &[])
    );
}

#[test]
fn undo_and_redo_during_a_run_record_nothing() {
    let (_directory, mut app, _handle) = saved_app("Alpha");
    send(&mut app, "edit it");
    api(&mut app, metadata("AI Title"));

    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(song_title(&app), "", "the undo actually reverted the edit");

    press_with(&mut app, KeyCode::Char('y'), KeyModifiers::CONTROL);
    assert_eq!(
        song_title(&app),
        "AI Title",
        "the redo actually reapplied it"
    );

    assert_eq!(
        memory_history(&app),
        prompt_op("edit it", &["Updated song metadata"]),
        "undo and redo add no entries of their own"
    );
}

#[test]
fn api_undo_and_redo_during_a_run_record_nothing() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    send(&mut app, "edit it");
    api(&mut app, metadata("AI Title"));

    api(&mut app, OperationRequest::Undo);
    assert_eq!(song_title(&app), "", "the undo actually reverted the edit");

    api(&mut app, OperationRequest::Redo);
    assert_eq!(
        song_title(&app),
        "AI Title",
        "the redo actually reapplied it"
    );

    assert_eq!(
        memory_history(&app),
        prompt_op("edit it", &["Updated song metadata"]),
        "API undo and redo add no entries of their own"
    );
    assert_eq!(
        file_entries(&directory, "Alpha"),
        file_prompt_op("edit it", &["Updated song metadata"])
    );
}

#[test]
fn noop_api_mutations_during_a_run_record_nothing() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    send(&mut app, "edit it");

    // Setting the values the song already holds is not a mutation.
    api(&mut app, metadata(""));
    assert_eq!(
        memory_history(&app),
        prompt_op("edit it", &[]),
        "an unchanged set summarises to nothing"
    );

    api(&mut app, metadata("AI Title"));
    api(&mut app, metadata("AI Title"));
    assert_eq!(
        memory_history(&app),
        prompt_op("edit it", &["Updated song metadata"]),
        "only the real change records, exactly once"
    );
    assert_eq!(
        file_entries(&directory, "Alpha"),
        file_prompt_op("edit it", &["Updated song metadata"])
    );
}

#[test]
fn reads_and_app_state_operations_during_a_run_record_nothing() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    seed_one_slot(&mut app);
    send(&mut app, "look around");

    api(&mut app, OperationRequest::ListSongs);
    api(&mut app, OperationRequest::GetLibrary);
    api(&mut app, OperationRequest::GetPlayback);
    api(&mut app, OperationRequest::StartSongPlayback);
    api(
        &mut app,
        OperationRequest::SetInputOctave { input_octave: 4 },
    );
    api(&mut app, OperationRequest::StopPlayback);

    assert_eq!(app.input_octave(), 4, "the app-state calls really ran");
    assert_eq!(memory_history(&app), prompt_op("look around", &[]));
    assert_eq!(
        file_entries(&directory, "Alpha"),
        file_prompt_op("look around", &[])
    );
}

#[test]
fn api_mutations_without_an_active_run_record_nothing() {
    let (directory, mut app, handle) = saved_app("Alpha");

    // No run has ever started.
    api(&mut app, metadata("Idle Title"));
    assert_eq!(song_title(&app), "Idle Title", "the mutation applied");
    assert!(memory_history(&app).is_empty());
    assert!(
        !sidecar_path(&directory, "Alpha").exists(),
        "no sidecar is written outside a run"
    );

    // A finished run is not active either.
    send_and_finish(&mut app, &handle, "too late");
    api(&mut app, metadata("Late Title"));
    assert_eq!(
        memory_history(&app),
        prompt_op("too late", &[]),
        "calls after the run ends record nothing"
    );
}

#[test]
fn failed_api_mutations_record_nothing() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    send(&mut app, "break things");

    let refused = execute_from_api(
        &mut app,
        OperationRequest::DeleteSong {
            name: "Alpha".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("delete without confirmation refuses");
    assert_eq!(refused.code(), "confirmation_needed");
    let missing = execute_from_api(
        &mut app,
        OperationRequest::OpenSong {
            name: "Nope".to_owned(),
            flags: discard(),
        },
    )
    .expect_err("opening a missing song fails");
    assert_eq!(missing.code(), "not_found");

    assert_eq!(
        app.filename(),
        Some("Alpha"),
        "nothing was deleted or opened"
    );
    assert_eq!(memory_history(&app), prompt_op("break things", &[]));
    assert_eq!(
        file_entries(&directory, "Alpha"),
        file_prompt_op("break things", &[])
    );
}

#[test]
fn api_plain_save_during_a_run_records_and_keeps_the_run() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    send(&mut app, "save it");

    api(&mut app, OperationRequest::SaveSong);

    assert!(
        app.chat.run.is_running(),
        "a plain save does not stop the run"
    );
    assert_eq!(
        memory_history(&app),
        prompt_op("save it", &["Saved song \"Alpha\""])
    );
    assert_eq!(
        file_entries(&directory, "Alpha"),
        file_prompt_op("save it", &["Saved song \"Alpha\""])
    );
}

#[test]
fn api_export_during_a_run_records_one_summary() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    seed_one_slot(&mut app);
    send(&mut app, "export it");

    api(&mut app, OperationRequest::ExportSong);

    assert!(
        directory.path().join("export/music.json").is_file(),
        "the export really wrote its file"
    );
    assert_eq!(
        memory_history(&app),
        prompt_op("export it", &["Exported song to export/music.json"])
    );
    assert_eq!(
        file_entries(&directory, "Alpha"),
        file_prompt_op("export it", &["Exported song to export/music.json"])
    );
}
