//! Session resets and blocked sidecars across file operations
//! (ticket 04 of Chat Session Resume): Clear chat's reset timing
//! and removal-failure retry, a failed Save As reset binding a
//! fresh session, and pre-feature/malformed sidecars staying
//! preserved and blocked through rename and plain save. Binding
//! moves live in [`super::chat_session_lifecycle`]; the fake
//! runner stands in for omp.

use std::fs;

use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use tempfile::TempDir;

use super::chat::is_canonical_uuid;
use super::chat_history::{
    discard, frame_text, memory_history, run, saved_app, send, send_and_finish, sidecar_path,
};
use super::chat_session_box::{SESSION_ALPHA, session_box_text};
use super::chat_session_disabled::{ctrl_r, disabled_shown, sidecar_json};
use super::{press, press_with, seed_song};
use crate::ui::App;
use crate::ui::operations::{ConfirmFlags, OperationRequest, execute};

const SHIFT_CTRL: KeyModifiers = KeyModifiers::CONTROL.union(KeyModifiers::SHIFT);

/// Seed `name`'s sidecar with one prompt entry and the given session
/// fields (a comma-free JSON fragment, possibly empty).
fn seed_session_sidecar(directory: &TempDir, name: &str, session_fields: &str) -> String {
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
    fs::write(sidecar_path(directory, name), &text).expect("seed sidecar");
    text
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

/// Answer the Clear chat confirmation with its default-focus move.
fn confirm_dialog(app: &mut App) {
    press(app, KeyCode::Left);
    press(app, KeyCode::Enter);
}

/// Press Ctrl+Shift+X (Clear chat).
fn clear_chord(app: &mut App) {
    press_with(app, KeyCode::Char('X'), SHIFT_CTRL);
}

#[test]
fn clear_without_a_sidecar_resets_in_memory_and_persists_only_on_the_next_send() {
    let (directory, mut app, handle) = saved_app("Alpha");
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app), "memory-only disabled state");
    let memory_id = session_box_text(&mut app);
    assert!(
        !sidecar_path(&directory, "Alpha").exists(),
        "no sidecar before the first history save"
    );

    clear_chord(&mut app);
    assert!(app.dialog.is_none(), "nothing to confirm over");
    assert!(app.chat.history.is_empty(), "conversation reset");
    let shown = session_box_text(&mut app);
    assert!(is_canonical_uuid(&shown), "fresh id: {shown}");
    assert_ne!(shown, memory_id, "clear mints a fresh id");
    assert!(!disabled_shown(&mut app), "clear re-enables");
    assert!(
        !sidecar_path(&directory, "Alpha").exists(),
        "the fresh in-memory state is not persisted by Clear itself"
    );

    send_and_finish(&mut app, &handle, "after clear");
    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(value["omp_session_id"], shown);
    assert_eq!(value["session_disabled"], false);
}

#[test]
fn clear_removal_failure_keeps_the_conversation_and_session_then_retries() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    seed_session_sidecar(
        &directory,
        "Alpha",
        &format!(r#""omp_session_id":"{SESSION_ALPHA}","session_disabled":true"#),
    );
    open_saved(&mut app, "Alpha");
    let path = sidecar_path(&directory, "Alpha");
    // A directory where the sidecar belongs makes removal fail.
    fs::remove_file(&path).expect("remove seeded file");
    fs::create_dir(&path).expect("block the sidecar path");

    clear_chord(&mut app);
    assert!(app.dialog.is_some(), "clear confirms over the blocked path");
    confirm_dialog(&mut app);
    let text = frame_text(&mut app);
    assert!(
        text.contains("Could not clear chat history"),
        "removal failure reported: {text}"
    );
    assert_eq!(session_box_text(&mut app), SESSION_ALPHA);
    assert!(disabled_shown(&mut app), "session kept after failed clear");
    assert_eq!(memory_history(&app).len(), 1, "conversation kept");

    // Unblocking lets the next Clear reset to a fresh enabled state.
    fs::remove_dir(&path).expect("unblock the sidecar path");
    clear_chord(&mut app);
    assert!(app.chat.history.is_empty(), "retry clears the conversation");
    let shown = session_box_text(&mut app);
    assert_ne!(shown, SESSION_ALPHA, "retry mints a fresh id");
    assert!(!disabled_shown(&mut app), "retry re-enables");
    assert!(!path.exists(), "clear creates no sidecar by itself");
}

#[test]
fn a_failed_save_as_reset_binds_a_fresh_enabled_session() {
    let (directory, mut app, handle) = saved_app("Alpha");
    seed_song(directory.path(), "Beta");
    seed_session_sidecar(
        &directory,
        "Alpha",
        &format!(r#""omp_session_id":"{SESSION_ALPHA}""#),
    );
    open_saved(&mut app, "Alpha");
    // Beta's sidecar path is a directory, so resetting it fails.
    fs::create_dir(sidecar_path(&directory, "Beta")).expect("block Beta's sidecar path");

    let result = execute(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags {
                overwrite: true,
                ..ConfirmFlags::none()
            },
        },
    );
    assert!(result.is_err(), "the reset failure is reported: {result:?}");
    assert_eq!(app.filename(), Some("Beta"));
    let shown = session_box_text(&mut app);
    assert!(is_canonical_uuid(&shown), "fresh id: {shown}");
    assert_ne!(shown, SESSION_ALPHA, "the source id is never adopted");
    assert!(!disabled_shown(&mut app), "the fresh binding is enabled");
    assert!(app.chat.history.is_empty(), "no target history adopted");
    assert!(app.chat.sidecar_error.is_none());

    fs::remove_dir(sidecar_path(&directory, "Beta")).expect("unblock Beta's sidecar");
    send_and_finish(&mut app, &handle, "beta fresh start");
    let value = sidecar_json(&directory, "Beta");
    assert_eq!(value["omp_session_id"], shown);
    assert_eq!(value["session_disabled"], false);
}

#[test]
fn malformed_sidecars_stay_preserved_and_blocked_through_rename_and_plain_save() {
    let (directory, mut app, handle) = saved_app("Broken");
    let malformed = seed_session_sidecar(&directory, "Broken", r#""omp_session_id":"not-a-uuid""#);
    open_saved(&mut app, "Broken");
    assert!(frame_text(&mut app).contains("malformed"));
    let memory_id = session_box_text(&mut app);
    assert!(is_canonical_uuid(&memory_id));
    let path = sidecar_path(&directory, "Broken");

    // Plain save rewrites only the song file: bytes and block stay.
    assert!(app.save_to("Broken", None), "plain save");
    assert_eq!(fs::read_to_string(&path).expect("bytes"), malformed);
    send(&mut app, "hello?");
    assert!(handle.borrow().prompts.is_empty(), "sending stays blocked");
    assert_eq!(fs::read_to_string(&path).expect("bytes"), malformed);

    // Renaming the open malformed song moves the bytes verbatim and
    // keeps the block (and the in-memory session display) in place.
    run(
        &mut app,
        OperationRequest::RenameSong {
            name: "Broken".to_owned(),
            new_name: "BrokenRenamed".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );
    let renamed = sidecar_path(&directory, "BrokenRenamed");
    assert_eq!(
        fs::read_to_string(&renamed).expect("moved bytes"),
        malformed,
        "malformed bytes move verbatim"
    );
    assert!(!path.exists(), "old sidecar path gone");
    assert_eq!(session_box_text(&mut app), memory_id);
    send(&mut app, "still there?");
    assert!(handle.borrow().prompts.is_empty(), "still blocked");
    assert_eq!(fs::read_to_string(&renamed).expect("bytes"), malformed);

    // Save As away from the malformed song resets to a fresh enabled
    // binding that can send, while the malformed file stays untouched.
    run(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Fresh".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );
    let shown = session_box_text(&mut app);
    assert!(is_canonical_uuid(&shown));
    assert_ne!(shown, memory_id, "Save As mints a fresh session id");
    assert!(
        app.chat.sidecar_error.is_none(),
        "the new binding is unblocked"
    );
    assert_eq!(
        fs::read_to_string(&renamed).expect("bytes"),
        malformed,
        "the malformed source sidecar is untouched"
    );
    send_and_finish(&mut app, &handle, "fresh start");
    assert_eq!(handle.borrow().prompts.len(), 1, "the fresh binding sends");
    let value = sidecar_json(&directory, "Fresh");
    assert_eq!(value["omp_session_id"], shown);
    assert_eq!(value["session_disabled"], false);
}

#[test]
fn pre_feature_sidecar_defaults_survive_plain_save_and_persist_on_toggle() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    let seeded = seed_session_sidecar(&directory, "Alpha", "");
    open_saved(&mut app, "Alpha");
    let shown = session_box_text(&mut app);
    assert!(is_canonical_uuid(&shown), "fresh id in memory: {shown}");
    assert!(!disabled_shown(&mut app), "missing flag means enabled");
    let path = sidecar_path(&directory, "Alpha");
    assert_eq!(
        fs::read_to_string(&path).expect("bytes"),
        seeded,
        "opening does not rewrite the pre-feature file"
    );

    assert!(app.save_to("Alpha", None), "plain save");
    assert_eq!(
        fs::read_to_string(&path).expect("bytes"),
        seeded,
        "plain save does not rewrite the sidecar either"
    );

    // The toggle persists immediately because a sidecar file exists,
    // writing the in-memory defaults alongside the flag change.
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app));
    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(value["omp_session_id"], shown);
    assert_eq!(value["session_disabled"], true);
}
