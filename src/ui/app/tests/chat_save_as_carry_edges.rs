//! Brand-new-target Save As edge cases: a malformed or untitled
//! source falls through to the reset path, and a sidecar-move failure
//! during a carry keeps the carried state live. Core carry behaviour
//! lives in [`super::chat_save_as_carry`]. Shared helpers live in
//! [`super::chat_history`] and siblings; the fake runner stands in
//! for omp.

use std::fs;

use ratatui::crossterm::event::KeyCode;
use tempfile::TempDir;

use super::chat::is_canonical_uuid;
use super::chat_history::{
    discard, emit, file_entries, frame_text, memory_history, run, saved_app, send, send_and_finish,
    sidecar_path,
};
use super::chat_operation_summaries::api;
use super::chat_session_box::{back_to_input, session_box_text, set_box};
use super::chat_session_disabled::{disabled_shown, sidecar_json};
use super::press;
use crate::ui::App;
use crate::ui::chat::runner::ChatEvent;
use crate::ui::chat::state::HistoryKind;
use crate::ui::operations::{ConfirmFlags, OperationRequest, execute_from_api};
use crate::ui::widgets::TextField;

/// Seed `name`'s sidecar with one prompt entry and the given session
/// fields (a comma-free JSON fragment, possibly empty).
fn seed_session_sidecar(directory: &TempDir, name: &str, session_fields: &str) {
    let fields = if session_fields.is_empty() {
        String::new()
    } else {
        format!("{session_fields},")
    };
    let text = format!(
        r#"{{"version":1,{fields}"entries":[
          {{"kind":"prompt","text":"seeded prompt","timestamp":"2026-12-16T09:00:00Z"}}
        ]}}"#
    );
    fs::write(sidecar_path(directory, name), text).expect("seed sidecar");
}

/// Open `name` (already saved on disk) from a fresh app state.
fn open_saved(app: &mut App, name: &str) {
    app.new_song();
    run(
        app,
        OperationRequest::OpenSong {
            name: name.to_owned(),
            flags: discard(),
        },
    );
}

/// Put an uncommitted draft in the session box. Key-driven editing is
/// inert while disabled or running, so the draft state is set directly
/// (the same seam other session tests use for a garbage draft).
fn set_box_draft(app: &mut App, text: &str) {
    app.chat.session_id_input = TextField::new(text);
}

/// Type into the prompt input without sending.
fn type_input(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

#[test]
fn malformed_source_save_as_binds_fresh_and_preserves_the_source_bytes() {
    let (directory, mut app, handle) = saved_app("Broken");
    let malformed = r#"{"version":1,"omp_session_id":"not-a-uuid","entries":[]}"#;
    fs::write(sidecar_path(&directory, "Broken"), malformed).expect("seed malformed sidecar");
    open_saved(&mut app, "Broken");
    assert!(app.chat.sidecar_error.is_some(), "source is blocked");
    let memory_id = session_box_text(&mut app);
    seed_session_sidecar(&directory, "Fresh", "");

    run(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Fresh".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );

    assert_eq!(app.filename(), Some("Fresh"));
    assert!(memory_history(&app).is_empty(), "target binds empty");
    assert!(
        app.chat.sidecar_error.is_none(),
        "no malformed block on the new binding"
    );
    let shown = session_box_text(&mut app);
    assert!(is_canonical_uuid(&shown), "fresh id: {shown}");
    assert_ne!(shown, memory_id);
    assert!(!disabled_shown(&mut app), "target starts enabled");
    assert_eq!(
        fs::read_to_string(sidecar_path(&directory, "Broken")).expect("source bytes"),
        malformed,
        "malformed source bytes stay preserved under the source name"
    );
    assert!(
        !sidecar_path(&directory, "Fresh").exists(),
        "orphan target sidecar reset"
    );

    send_and_finish(&mut app, &handle, "fresh start");
    assert_eq!(sidecar_json(&directory, "Fresh")["omp_session_id"], shown);
}

#[test]
fn api_malformed_source_save_as_writes_no_summary_over_the_corrupt_sidecar() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    send(&mut app, "work");
    let stored = session_box_text(&mut app);
    let malformed = r#"{"version":1,"omp_session_id":"not-a-uuid","entries":[]}"#;
    fs::write(sidecar_path(&directory, "Alpha"), malformed).expect("corrupt sidecar mid-run");

    api(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );

    assert_eq!(app.filename(), Some("Beta"));
    assert!(memory_history(&app).is_empty(), "reset path binds fresh");
    assert_ne!(session_box_text(&mut app), stored, "fresh session id");
    assert_eq!(
        fs::read_to_string(sidecar_path(&directory, "Alpha")).expect("bytes"),
        malformed,
        "no summary written over the preserved corrupt sidecar"
    );
    assert!(
        !sidecar_path(&directory, "Beta").exists(),
        "no summary recorded into the fresh target either"
    );
}

#[test]
fn untitled_save_as_follows_the_reset_path_for_new_and_existing_targets() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send_and_finish(&mut app, &handle, "alpha prompt");

    // Untitled source, brand-new target with an orphan sidecar.
    app.new_song();
    let before = session_box_text(&mut app);
    seed_session_sidecar(&directory, "Beta", "");

    run(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );
    assert_eq!(app.filename(), Some("Beta"));
    assert!(memory_history(&app).is_empty(), "no carry from untitled");
    let shown = session_box_text(&mut app);
    assert!(is_canonical_uuid(&shown), "fresh id: {shown}");
    assert_ne!(shown, before);
    assert!(!disabled_shown(&mut app));
    assert!(
        !sidecar_path(&directory, "Beta").exists(),
        "orphan target sidecar reset"
    );
    assert_eq!(
        file_entries(&directory, "Alpha"),
        [("prompt".to_owned(), "alpha prompt".to_owned())],
        "the previous song's sidecar is untouched"
    );

    send_and_finish(&mut app, &handle, "beta prompt");
    assert_eq!(sidecar_json(&directory, "Beta")["omp_session_id"], shown);

    // Untitled source, existing target.
    app.new_song();
    let before = session_box_text(&mut app);
    run(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags {
                overwrite: true,
                ..ConfirmFlags::none()
            },
        },
    );
    assert_eq!(app.filename(), Some("Beta"));
    assert!(memory_history(&app).is_empty());
    assert_ne!(session_box_text(&mut app), before);
    assert!(!disabled_shown(&mut app));
    assert!(
        !sidecar_path(&directory, "Beta").exists(),
        "existing target sidecar reset"
    );
}

#[test]
fn move_failure_during_an_api_carry_keeps_state_and_run_and_records_no_summary() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send(&mut app, "work");
    assert!(app.chat.run.is_running());
    set_box_draft(&mut app, "drafty");
    type_input(&mut app, "queued draft");
    app.mark_edited();
    // A directory at the target sidecar path makes the move fail.
    fs::create_dir(sidecar_path(&directory, "Beta")).expect("block Beta's sidecar path");

    let result = execute_from_api(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );

    let error = result.expect_err("the move failure is returned to the caller");
    assert_eq!(error.code(), "io_error");
    assert_eq!(app.filename(), Some("Beta"), "song saved and bound");
    assert!(!app.dirty, "dirty cleared by the successful song write");
    assert!(directory.path().join("Beta.bgmrat").exists());
    assert!(app.chat.run.is_running(), "active run kept");
    assert_eq!(handle.borrow().stops, 0, "run never stopped");
    assert_eq!(
        memory_history(&app),
        [(HistoryKind::Prompt, "work".to_owned())],
        "conversation kept; no failed-operation summary recorded"
    );
    assert_eq!(session_box_text(&mut app), "drafty", "box draft kept");
    assert_eq!(app.chat.input.value(), "queued draft", "prompt draft kept");
    assert!(app.chat.sidecar_error.is_none());
    assert_eq!(
        file_entries(&directory, "Alpha"),
        [("prompt".to_owned(), "work".to_owned())],
        "source sidecar may remain for the user/agent to resolve"
    );
    let text = frame_text(&mut app);
    assert!(text.contains("work"), "{text}");
    assert!(
        !text.contains("interrupted"),
        "no interruption entry: {text}"
    );
    assert!(
        !text.contains("Saved song as"),
        "no summary entry added: {text}"
    );

    emit(&handle, ChatEvent::AgentEnd);
    let _ = frame_text(&mut app);
}

#[test]
fn move_failure_during_a_manual_carry_keeps_the_conversation_live() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send_and_finish(&mut app, &handle, "alpha prompt");
    let stored = session_box_text(&mut app);
    set_box(&mut app, "drafty");
    back_to_input(&mut app);
    type_input(&mut app, "unsent draft");
    app.mark_edited();
    fs::create_dir(sidecar_path(&directory, "Beta")).expect("block Beta's sidecar path");

    assert!(
        !app.save_to("Beta", None),
        "the failure is surfaced by the UI"
    );
    assert_eq!(app.filename(), Some("Beta"));
    assert!(!app.dirty);
    assert_eq!(
        memory_history(&app),
        [(HistoryKind::Prompt, "alpha prompt".to_owned())]
    );
    assert_eq!(session_box_text(&mut app), "drafty");
    assert_eq!(app.chat.input.value(), "unsent draft");
    assert_eq!(
        file_entries(&directory, "Alpha"),
        [("prompt".to_owned(), "alpha prompt".to_owned())],
        "the source sidecar remains on disk"
    );
    let text = frame_text(&mut app);
    assert!(
        !text.contains("interrupted"),
        "no interruption entry: {text}"
    );

    // Sending still works against the carried session once the blocked
    // path is cleared: restore the committed id in the box (the invalid
    // draft would refuse the send) and the next history write creates
    // Beta's sidecar.
    fs::remove_dir(sidecar_path(&directory, "Beta")).expect("unblock Beta's sidecar path");
    set_box_draft(&mut app, &stored);
    send_and_finish(&mut app, &handle, "after failure");
    let value = sidecar_json(&directory, "Beta");
    assert_eq!(value["omp_session_id"], stored);
}
