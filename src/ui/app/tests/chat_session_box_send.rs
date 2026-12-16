//! Session box send-time behavior at the app seam: draft
//! normalization/validation, empty generation, commit only after a
//! successful runner start, validation ordering, and the draft
//! lifecycle across rebinds. Shared box helpers live in
//! [`super::chat_session_box`]; the fake runner stands in for omp.

use std::fs;

use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use tempfile::TempDir;

use super::chat::{enabled_app, is_canonical_uuid, send};
use super::chat_history::{
    discard, frame_text, install_skill, run, saved_app, send_and_finish, sidecar_path,
};
use super::chat_session_box::{
    CANDIDATE_B, CANDIDATE_C, SESSION_ALPHA, SESSION_BETA, back_to_input, focus_session,
    prompt_row, replace_box, session_box_text, set_box,
};
use super::{app, press, press_with};
use crate::ui::App;
use crate::ui::chat::runner::ChatEvent;
use crate::ui::chat::state::ChatFocus;
use crate::ui::operations::{ConfirmFlags, OperationRequest};
use crate::ui::screen::Tab;
use crate::ui::test_support::FakeChatRunner;

const SHIFT_CTRL: KeyModifiers = KeyModifiers::CONTROL.union(KeyModifiers::SHIFT);

/// The parsed sidecar JSON for `name`.
fn sidecar_json(directory: &TempDir, name: &str) -> serde_json::Value {
    let raw = fs::read_to_string(sidecar_path(directory, name)).expect("sidecar readable");
    serde_json::from_str(&raw).expect("sidecar is plain JSON")
}

/// Seed `name`'s sidecar with one prompt entry and the given session fields.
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

#[test]
fn valid_draft_is_normalized_and_committed_and_persisted_only_after_a_successful_start() {
    let (directory, mut app, handle) = saved_app("Alpha");
    seed_session_sidecar(
        &directory,
        "Alpha",
        &format!(r#""omp_session_id":"{SESSION_ALPHA}""#),
    );
    open_saved(&mut app, "Alpha");
    assert_eq!(session_box_text(&mut app), SESSION_ALPHA);

    // BBBB nibbles are neither v4 nor a valid variant: format-only
    // validation must accept them once trimmed/lowercased.
    set_box(&mut app, "  BBBBBBBB-BBBB-BBBB-BBBB-BBBBBBBBBBBB  ");
    assert_eq!(
        sidecar_json(&directory, "Alpha")["omp_session_id"],
        SESSION_ALPHA,
        "a draft edit alone never reaches the sidecar"
    );
    back_to_input(&mut app);
    send(&mut app, "hello session");

    let argv = &handle.borrow().argvs[0];
    assert_eq!(argv[4], "--session-id");
    assert_eq!(argv[5], CANDIDATE_B, "normalized candidate runs: {argv:?}");
    handle.borrow().emit(ChatEvent::AgentEnd);
    let _ = frame_text(&mut app);
    assert_eq!(
        session_box_text(&mut app),
        CANDIDATE_B,
        "box replaced with the normalized committed id"
    );
    assert_eq!(
        sidecar_json(&directory, "Alpha")["omp_session_id"],
        CANDIDATE_B,
        "committed id persisted with the send's history save"
    );
}

#[test]
fn invalid_draft_refuses_the_send_keeps_the_text_and_starts_no_run() {
    let (directory, mut app, handle) = saved_app("Alpha");
    seed_session_sidecar(
        &directory,
        "Alpha",
        &format!(r#""omp_session_id":"{SESSION_ALPHA}""#),
    );
    open_saved(&mut app, "Alpha");
    set_box(&mut app, "not-a-uuid!");
    back_to_input(&mut app);
    send(&mut app, "hello");

    let text = frame_text(&mut app);
    assert!(text.contains("Invalid session id"), "{text}");
    assert!(
        handle.borrow().prompts.is_empty(),
        "no run (and no fallback)"
    );
    assert_eq!(
        session_box_text(&mut app),
        "not-a-uuid!",
        "invalid text kept"
    );
    assert!(prompt_row(&mut app).contains("hello"), "prompt kept");
    assert_eq!(
        sidecar_json(&directory, "Alpha")["omp_session_id"],
        SESSION_ALPHA,
        "stored id untouched, never the invalid draft"
    );
}

#[test]
fn empty_trimmed_box_generates_a_fresh_v4_candidate_at_send() {
    let (directory, mut app, handle) = enabled_app();
    let initial = session_box_text(&mut app);
    set_box(&mut app, "   ");
    back_to_input(&mut app);
    send(&mut app, "fresh session");

    let argv = &handle.borrow().argvs[0];
    let generated = argv[5].clone();
    assert!(is_canonical_uuid(&generated), "{generated}");
    assert_eq!(&generated[14..15], "4", "v4 layout: {generated}");
    assert!(
        ["8", "9", "a", "b"].contains(&&generated[19..20]),
        "v4 variant: {generated}"
    );
    assert_ne!(generated, initial, "a fresh id, not the stored one");
    assert!(!argv.iter().any(|part| part == "--no-session"), "{argv:?}");
    handle.borrow().emit(ChatEvent::AgentEnd);
    let _ = frame_text(&mut app);
    assert_eq!(
        session_box_text(&mut app),
        generated,
        "box shows the new id"
    );
    assert_eq!(
        sidecar_json(&directory, "ChatSong")["omp_session_id"],
        generated
    );
}

#[test]
fn failed_start_keeps_the_candidate_as_an_uncommitted_draft() {
    let (directory, mut app, handle) = saved_app("Alpha");
    seed_session_sidecar(
        &directory,
        "Alpha",
        &format!(r#""omp_session_id":"{SESSION_ALPHA}""#),
    );
    open_saved(&mut app, "Alpha");
    set_box(&mut app, "  CCCCCCCC-CCCC-CCCC-CCCC-CCCCCCCCCCCC");
    back_to_input(&mut app);
    handle.borrow_mut().fail_start = Some("omp missing (test)".to_owned());
    send(&mut app, "retry me");

    let text = frame_text(&mut app);
    assert!(text.contains("omp missing (test)"), "error line: {text}");
    assert!(handle.borrow().prompts.is_empty(), "nothing ran");
    assert_eq!(
        session_box_text(&mut app),
        CANDIDATE_C,
        "candidate stays as the uncommitted draft"
    );
    assert_eq!(
        sidecar_json(&directory, "Alpha")["omp_session_id"],
        SESSION_ALPHA,
        "failed start commits/persists nothing"
    );

    handle.borrow_mut().fail_start = None;
    press(&mut app, KeyCode::Enter);
    assert_eq!(
        handle.borrow().argvs[0][5],
        CANDIDATE_C,
        "retry commits the same candidate"
    );
}

#[test]
fn failed_start_keeps_a_generated_id_as_a_draft_and_creates_no_sidecar() {
    let (directory, mut app, handle) = enabled_app();
    set_box(&mut app, "");
    back_to_input(&mut app);
    handle.borrow_mut().fail_start = Some("omp missing (test)".to_owned());
    send(&mut app, "retry me too");

    let generated = session_box_text(&mut app);
    assert!(is_canonical_uuid(&generated), "{generated}");
    assert_eq!(&generated[14..15], "4", "generated v4 layout: {generated}");
    assert!(
        !sidecar_path(&directory, "ChatSong").exists(),
        "the failure by itself creates no sidecar"
    );

    handle.borrow_mut().fail_start = None;
    press(&mut app, KeyCode::Enter);
    assert_eq!(
        handle.borrow().argvs[0][5],
        generated,
        "retry reuses the generated draft instead of minting another"
    );
}

#[test]
fn invalid_session_id_refuses_before_the_api_starts() {
    let (directory, mut app, _log) = app();
    install_skill(directory.path());
    let (fake, handle) = FakeChatRunner::new();
    app.chat_runner = Box::new(fake);
    assert!(app.save_to("ApiOrder", None), "song saves");
    app.tick(); // syncs the chat binding without activating the tab
    assert!(app.api_endpoint().is_none(), "API not started yet");
    app.tab = Tab::Chat; // on the tab without the activation API start

    set_box(&mut app, "bad-id");
    back_to_input(&mut app);
    send(&mut app, "hello");
    assert!(frame_text(&mut app).contains("Invalid session id"));
    assert!(handle.borrow().prompts.is_empty(), "nothing ran");
    assert!(
        app.api_endpoint().is_none(),
        "validation refused before API start"
    );

    focus_session(&mut app);
    replace_box(&mut app, SESSION_BETA);
    back_to_input(&mut app);
    press(&mut app, KeyCode::Enter);
    assert!(app.api_endpoint().is_some(), "a valid send starts the API");
    assert_eq!(handle.borrow().argvs[0][5], SESSION_BETA);
}

#[test]
fn session_validation_runs_after_the_malformed_sidecar_refusal() {
    let (directory, mut app, handle) = saved_app("Broken");
    seed_session_sidecar(&directory, "Broken", r#""omp_session_id":"not-a-uuid""#);
    open_saved(&mut app, "Broken");
    set_box(&mut app, "also-bad");
    back_to_input(&mut app);
    send(&mut app, "hello");

    let text = frame_text(&mut app);
    assert!(
        text.contains("to reset it before sending"),
        "malformed refusal wins: {text}"
    );
    assert!(
        !text.contains("Invalid session id"),
        "session validation never reached: {text}"
    );
    assert!(handle.borrow().prompts.is_empty(), "nothing ran");
    assert_eq!(session_box_text(&mut app), "also-bad", "draft kept");
}

#[test]
fn drafts_survive_plain_save_and_rename_open() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send_and_finish(&mut app, &handle, "alpha prompt");
    let stored = session_box_text(&mut app);

    set_box(&mut app, "drafty");
    back_to_input(&mut app);
    assert_eq!(
        session_box_text(&mut app),
        "drafty",
        "draft survives focus moves"
    );
    assert!(app.save_to("Alpha", None), "plain save");
    assert_eq!(
        session_box_text(&mut app),
        "drafty",
        "plain save keeps draft"
    );

    run(
        &mut app,
        OperationRequest::RenameSong {
            name: "Alpha".to_owned(),
            new_name: "AlphaRenamed".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );
    assert_eq!(app.filename(), Some("AlphaRenamed"));
    assert_eq!(
        session_box_text(&mut app),
        "drafty",
        "rename-open keeps the draft"
    );
    assert_eq!(
        sidecar_json(&directory, "AlphaRenamed")["omp_session_id"],
        stored,
        "the draft was never persisted by save/rename"
    );
}

#[test]
fn a_different_conversation_rebind_and_clear_chat_reset_the_draft() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    assert!(app.save_to("Beta", None), "Beta song file exists");
    seed_session_sidecar(
        &directory,
        "Alpha",
        &format!(r#""omp_session_id":"{SESSION_ALPHA}""#),
    );
    seed_session_sidecar(
        &directory,
        "Beta",
        &format!(r#""omp_session_id":"{SESSION_BETA}","session_disabled":true"#),
    );
    open_saved(&mut app, "Alpha");
    set_box(&mut app, "drafty");
    open_saved(&mut app, "Beta");
    assert_eq!(
        session_box_text(&mut app),
        SESSION_BETA,
        "switching conversations resets the draft to the new stored id"
    );

    // The rebind did not move focus, so the box is still focused.
    assert_eq!(app.chat.focus, ChatFocus::SessionId);
    replace_box(&mut app, "drafty2");
    press_with(&mut app, KeyCode::Char('X'), SHIFT_CTRL);
    assert!(app.dialog.is_some(), "clear confirms over the sidecar");
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    let shown = session_box_text(&mut app);
    assert_ne!(shown, SESSION_BETA, "clear mints a fresh id");
    assert_ne!(shown, "drafty2", "clear discards the draft");
    assert!(is_canonical_uuid(&shown), "{shown}");
    assert!(
        !frame_text(&mut app).contains("(disabled — no session)"),
        "clear re-enables: {}",
        frame_text(&mut app)
    );
}
