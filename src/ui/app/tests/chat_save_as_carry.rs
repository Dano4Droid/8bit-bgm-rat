//! Brand-new-target Save As chat continuity: the live conversation,
//! session state and drafts carry to the new song name, the sidecar
//! moves, and an active run continues — while overwrite-existing,
//! untitled-source and malformed-source Save As keep the reset path.
//! Shared helpers live in [`super::chat_history`] and siblings; the
//! fake runner stands in for omp.

use std::fs;

use ratatui::crossterm::event::KeyCode;
use tempfile::TempDir;

use super::chat::is_canonical_uuid;
use super::chat_history::{
    discard, emit, file_entries, frame_text, memory_history, run, saved_app, send, send_and_finish,
    sidecar_path,
};
use super::chat_operation_summaries::{api, file_prompt_op, prompt_op};
use super::chat_session_box::{back_to_input, session_box_text, set_box};
use super::chat_session_disabled::{ctrl_r, disabled_shown, sidecar_json};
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
fn brand_new_save_as_carries_conversation_session_disabled_and_drafts() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    send_and_finish(&mut app, &_handle, "alpha prompt");
    let stored = session_box_text(&mut app);
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app), "disabled before Save As");
    assert_eq!(sidecar_json(&directory, "Alpha")["omp_session_id"], stored);
    set_box_draft(&mut app, "drafty");
    type_input(&mut app, "unsent draft");
    app.mark_edited();

    run(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );

    assert_eq!(app.filename(), Some("Beta"));
    assert!(!app.dirty, "Save As clears dirty");
    assert_eq!(app.chat.bound_filename.as_deref(), Some("Beta"));
    assert_eq!(
        memory_history(&app),
        [(HistoryKind::Prompt, "alpha prompt".to_owned())],
        "transcript/history carried"
    );
    assert_eq!(session_box_text(&mut app), "drafty", "box draft carried");
    assert_eq!(
        app.chat.input.value(),
        "unsent draft",
        "prompt-input draft carried"
    );
    assert!(disabled_shown(&mut app), "disabled flag carried");
    assert!(
        directory.path().join("Alpha.bgmrat").exists(),
        "original song file stays"
    );
    assert!(directory.path().join("Beta.bgmrat").exists());
    assert!(
        !sidecar_path(&directory, "Alpha").exists(),
        "source sidecar moved away"
    );
    assert_eq!(
        file_entries(&directory, "Beta"),
        [("prompt".to_owned(), "alpha prompt".to_owned())]
    );
    let value = sidecar_json(&directory, "Beta");
    assert_eq!(value["omp_session_id"], stored, "session id carried");
    assert_eq!(value["session_disabled"], true);
    let text = frame_text(&mut app);
    assert!(text.contains("alpha prompt"), "{text}");
    assert!(!text.contains("interrupted"), "no interruption: {text}");

    // Reopening the target restores the carried history/session.
    open_saved(&mut app, "Beta");
    assert_eq!(
        memory_history(&app),
        [(HistoryKind::Prompt, "alpha prompt".to_owned())]
    );
    assert_eq!(session_box_text(&mut app), stored);
    assert!(disabled_shown(&mut app));

    // Reopening the original starts fresh: its sidecar moved away.
    open_saved(&mut app, "Alpha");
    assert!(memory_history(&app).is_empty(), "original starts fresh");
    let shown = session_box_text(&mut app);
    assert!(is_canonical_uuid(&shown), "fresh id: {shown}");
    assert_ne!(shown, stored);
    assert!(!disabled_shown(&mut app), "original starts enabled");
}

#[test]
fn active_run_continues_through_carried_save_as_and_later_summaries_stay_live() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send(&mut app, "save it elsewhere");
    let stored = session_box_text(&mut app);

    api(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );

    assert_eq!(app.filename(), Some("Beta"));
    assert!(app.chat.run.is_running(), "the run continues");
    assert_eq!(handle.borrow().stops, 0, "the run was never stopped");
    let text = frame_text(&mut app);
    assert!(
        !text.contains("interrupted"),
        "no interruption entry: {text}"
    );
    assert_eq!(
        memory_history(&app),
        prompt_op("save it elsewhere", &["Saved song as \"Beta\""]),
        "the Save As summary records live in the carried history"
    );
    assert_eq!(
        file_entries(&directory, "Beta"),
        file_prompt_op("save it elsewhere", &["Saved song as \"Beta\""])
    );
    assert!(
        !sidecar_path(&directory, "Alpha").exists(),
        "source sidecar moved to the target"
    );
    let value = sidecar_json(&directory, "Beta");
    assert_eq!(value["omp_session_id"], stored);
    assert_eq!(value["session_disabled"], false);

    // Later summaries from the same run record against the new binding.
    api(&mut app, OperationRequest::SaveSong);
    assert_eq!(
        memory_history(&app),
        prompt_op(
            "save it elsewhere",
            &["Saved song as \"Beta\"", "Saved song \"Beta\""]
        )
    );
    assert_eq!(
        file_entries(&directory, "Beta"),
        file_prompt_op(
            "save it elsewhere",
            &["Saved song as \"Beta\"", "Saved song \"Beta\""]
        )
    );

    // The next send after the run still resumes the carried session.
    emit(&handle, ChatEvent::AgentEnd);
    let _ = frame_text(&mut app);
    send_and_finish(&mut app, &handle, "next message");
    let argv = handle
        .borrow()
        .argvs
        .last()
        .expect("second send argv")
        .clone();
    assert!(
        argv.windows(2)
            .any(|pair| pair == ["--session-id", stored.as_str()]),
        "same session id after carry: {argv:?}"
    );
}

#[test]
fn disabled_run_stays_stateless_after_a_carried_save_as() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send_and_finish(&mut app, &handle, "before");
    let stored = session_box_text(&mut app);
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app));

    send(&mut app, "save it elsewhere");
    api(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );
    assert!(app.chat.run.is_running(), "the run continues");
    assert_eq!(session_box_text(&mut app), stored, "session state carried");
    assert!(disabled_shown(&mut app));
    let value = sidecar_json(&directory, "Beta");
    assert_eq!(value["omp_session_id"], stored);
    assert_eq!(value["session_disabled"], true);

    emit(&handle, ChatEvent::AgentEnd);
    let _ = frame_text(&mut app);
    send_and_finish(&mut app, &handle, "stateless again");
    let argv = handle.borrow().argvs.last().expect("argv").clone();
    assert!(argv.iter().any(|part| part == "--no-session"), "{argv:?}");
    assert!(
        !argv.iter().any(|part| part == "--session-id"),
        "still stateless when disabled: {argv:?}"
    );
}

#[test]
fn manual_carry_without_a_source_sidecar_stays_lazy_and_removes_an_orphan_target() {
    let (directory, mut app, handle) = saved_app("Alpha");
    assert!(
        !sidecar_path(&directory, "Alpha").exists(),
        "no source sidecar (memory-only session)"
    );
    let stored = session_box_text(&mut app);
    // An orphan sidecar with no Beta song file is not an existing target.
    seed_session_sidecar(&directory, "Beta", r#""omp_session_id":"not-carried""#);

    run(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );

    assert_eq!(app.filename(), Some("Beta"));
    assert!(
        !sidecar_path(&directory, "Beta").exists(),
        "orphan removed; manual carry creates no sidecar of its own"
    );
    assert_eq!(
        session_box_text(&mut app),
        stored,
        "the memory-only session carries"
    );

    // The next history write creates the target sidecar.
    send_and_finish(&mut app, &handle, "beta prompt");
    assert_eq!(
        file_entries(&directory, "Beta"),
        [("prompt".to_owned(), "beta prompt".to_owned())]
    );
    assert_eq!(sidecar_json(&directory, "Beta")["omp_session_id"], stored);
}

#[test]
fn api_carry_without_a_source_sidecar_creates_the_target_via_its_summary() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    send(&mut app, "work");
    let stored = session_box_text(&mut app);
    // The source sidecar is gone by Save As time (deleted externally);
    // the summary recording is the next history write.
    fs::remove_file(sidecar_path(&directory, "Alpha")).expect("remove source sidecar");

    api(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );

    assert_eq!(app.filename(), Some("Beta"));
    assert!(app.chat.run.is_running());
    assert_eq!(
        file_entries(&directory, "Beta"),
        file_prompt_op("work", &["Saved song as \"Beta\""])
    );
    assert_eq!(sidecar_json(&directory, "Beta")["omp_session_id"], stored);
    assert!(!sidecar_path(&directory, "Alpha").exists());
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
    assert_eq!(session_box_text(&mut app), "drafty");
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
