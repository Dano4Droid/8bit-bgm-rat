//! Previous-song operation-summary isolation (ticket 04 of Chat
//! Session Resume): an API-driven Open/New/Save As during a run
//! appends its summary to the pre-operation song's sidecar with that
//! song's snapshot session fields verbatim — never the live
//! binding's — and a malformed previous sidecar stays preserved.
//! File-operation lifecycle transitions live in
//! [`super::chat_session_lifecycle`]; the fake runner stands in
//! for omp.

use std::fs;

use super::chat_history::{discard, file_entries, frame_text, run, saved_app, send, sidecar_path};
use super::chat_operation_summaries::api;
use super::chat_session_box::{SESSION_ALPHA, SESSION_BETA, session_box_text};
use super::chat_session_disabled::{ctrl_r, disabled_shown, sidecar_json};
use super::seed_song;
use crate::ui::App;
use crate::ui::chat::session::SessionState;
use crate::ui::chat::state::{HistoryEntry, HistoryKind};
use crate::ui::operations::{ConfirmFlags, OperationRequest};
use crate::ui::test_support::FakeChatHandle;
use tempfile::TempDir;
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

/// A bound song whose session state exists only in memory: it was
/// toggled disabled with no sidecar, and the prompt's history save
/// failed against a blocked sidecar path (since unblocked), leaving
/// the on-disk file absent while the run is in flight. Returns the
/// in-memory session id the previous song must keep.
fn memory_only_previous_song() -> (TempDir, App, FakeChatHandle, String) {
    let (directory, mut app, handle) = saved_app("Alpha");
    seed_song(directory.path(), "Beta");
    seed_session_sidecar(
        &directory,
        "Beta",
        &format!(r#""omp_session_id":"{SESSION_BETA}""#),
    );
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app), "memory-only disabled state");
    let shown = session_box_text(&mut app);
    let path = sidecar_path(&directory, "Alpha");
    assert!(!path.exists(), "no Alpha sidecar yet");
    fs::create_dir(&path).expect("block Alpha's sidecar path");
    send(&mut app, "alpha work");
    assert!(
        frame_text(&mut app).contains("Could not save chat history"),
        "the blocked prompt save reports its failure"
    );
    assert_eq!(handle.borrow().prompts.len(), 1, "the run started");
    assert!(app.chat.run.is_running(), "run in flight");
    fs::remove_dir(&path).expect("unblock Alpha's sidecar path");
    (directory, app, handle, shown)
}

#[test]
fn api_open_summary_preserves_the_previous_songs_memory_only_session() {
    let (directory, mut app, _handle, shown) = memory_only_previous_song();

    api(
        &mut app,
        OperationRequest::OpenSong {
            name: "Beta".to_owned(),
            flags: discard(),
        },
    );

    // The summary lands in Alpha's sidecar with Alpha's snapshot
    // session fields, not a freshly invented or Beta's state.
    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(value["omp_session_id"], shown);
    assert_eq!(value["session_disabled"], true);
    assert_eq!(
        file_entries(&directory, "Alpha"),
        [
            ("prompt".to_owned(), "alpha work".to_owned()),
            ("operation".to_owned(), "Opened song \"Beta\"".to_owned()),
        ]
    );
    // Beta's own stored session is never stamped with Alpha's.
    let beta = sidecar_json(&directory, "Beta");
    assert_eq!(beta["omp_session_id"], SESSION_BETA);
    assert!(
        beta["session_disabled"].is_null(),
        "Beta's missing flag (enabled) is preserved verbatim"
    );
    assert_eq!(session_box_text(&mut app), SESSION_BETA);
}

#[test]
fn api_save_as_summary_preserves_the_previous_songs_memory_only_session() {
    let (directory, mut app, _handle, shown) = memory_only_previous_song();

    api(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags {
                overwrite: true,
                ..ConfirmFlags::none()
            },
        },
    );

    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(value["omp_session_id"], shown);
    assert_eq!(value["session_disabled"], true);
    assert_eq!(
        file_entries(&directory, "Alpha"),
        [
            ("prompt".to_owned(), "alpha work".to_owned()),
            ("operation".to_owned(), "Saved song as \"Beta\"".to_owned()),
        ]
    );
    assert!(
        !sidecar_path(&directory, "Beta").exists(),
        "the target sidecar was reset, not stamped with Alpha's summary"
    );
    let live = session_box_text(&mut app);
    assert_ne!(live, shown, "the live binding keeps its own session");
    assert!(!disabled_shown(&mut app));
}

#[test]
fn api_new_summary_preserves_the_previous_songs_memory_only_session() {
    let (directory, mut app, _handle, shown) = memory_only_previous_song();

    api(&mut app, OperationRequest::NewSong { flags: discard() });

    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(value["omp_session_id"], shown);
    assert_eq!(value["session_disabled"], true);
    assert_eq!(app.filename(), None);
    assert_ne!(
        session_box_text(&mut app),
        shown,
        "the new untitled binding keeps its own session"
    );
    assert!(!disabled_shown(&mut app));
}

#[test]
fn api_open_summary_preserves_stored_session_fields_verbatim() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    seed_song(directory.path(), "Beta");
    seed_session_sidecar(
        &directory,
        "Alpha",
        &format!(r#""omp_session_id":"{SESSION_ALPHA}","session_disabled":true"#),
    );
    seed_session_sidecar(
        &directory,
        "Beta",
        &format!(r#""omp_session_id":"{SESSION_BETA}""#),
    );
    open_saved(&mut app, "Alpha");
    send(&mut app, "alpha work");

    api(
        &mut app,
        OperationRequest::OpenSong {
            name: "Beta".to_owned(),
            flags: discard(),
        },
    );

    let alpha = sidecar_json(&directory, "Alpha");
    assert_eq!(alpha["omp_session_id"], SESSION_ALPHA);
    assert_eq!(alpha["session_disabled"], true);
    let beta = sidecar_json(&directory, "Beta");
    assert_eq!(beta["omp_session_id"], SESSION_BETA);
    assert!(beta["session_disabled"].is_null());
    assert_eq!(beta["entries"].as_array().expect("entries").len(), 1);
}

#[test]
fn api_open_summary_skips_a_previous_sidecar_malformed_at_append_time() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    seed_song(directory.path(), "Beta");
    seed_session_sidecar(
        &directory,
        "Beta",
        &format!(r#""omp_session_id":"{SESSION_BETA}""#),
    );
    send(&mut app, "alpha work");
    // The previous song's file turns malformed while the run is in
    // flight; the append must preserve its bytes and skip the summary.
    let malformed = r#"{"version":1,"omp_session_id":"not-a-uuid","entries":[]}"#;
    let path = sidecar_path(&directory, "Alpha");
    fs::write(&path, malformed).expect("corrupt Alpha's sidecar");

    api(
        &mut app,
        OperationRequest::OpenSong {
            name: "Beta".to_owned(),
            flags: discard(),
        },
    );

    assert_eq!(
        fs::read_to_string(&path).expect("bytes"),
        malformed,
        "malformed previous bytes preserved"
    );
    assert_eq!(app.filename(), Some("Beta"));
    assert_eq!(session_box_text(&mut app), SESSION_BETA);
    assert_eq!(
        sidecar_json(&directory, "Beta")["omp_session_id"],
        SESSION_BETA,
        "the live binding's sidecar is untouched"
    );
}

#[test]
fn api_open_summary_write_failure_reports_on_the_live_transcript() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    seed_song(directory.path(), "Beta");
    seed_session_sidecar(
        &directory,
        "Beta",
        &format!(r#""omp_session_id":"{SESSION_BETA}""#),
    );
    send(&mut app, "alpha work");
    // Block the atomic temp path so the append's write itself fails
    // while the previous sidecar still loads as valid.
    let temporary = directory.path().join("Alpha.bgmrat-chat.tmp");
    fs::create_dir(&temporary).expect("block Alpha's sidecar temp path");

    api(
        &mut app,
        OperationRequest::OpenSong {
            name: "Beta".to_owned(),
            flags: discard(),
        },
    );

    app.set_tab(crate::ui::screen::Tab::Chat);
    let text = frame_text(&mut app);
    assert!(
        text.contains("Could not save chat history"),
        "append failure reported on the live transcript: {text}"
    );
    assert_eq!(
        file_entries(&directory, "Alpha"),
        [("prompt".to_owned(), "alpha work".to_owned())],
        "the previous sidecar keeps its pre-append entries"
    );
    assert_eq!(app.filename(), Some("Beta"));
    assert_eq!(
        session_box_text(&mut app),
        SESSION_BETA,
        "the live binding is unaffected"
    );
    assert_eq!(
        sidecar_json(&directory, "Beta")["omp_session_id"],
        SESSION_BETA,
        "the live binding's sidecar is untouched"
    );
}

#[test]
fn appending_to_a_malformed_previous_sidecar_preserves_its_bytes() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    let malformed = seed_session_sidecar(&directory, "Broken", r#""session_disabled":"yes""#);
    let entry = || HistoryEntry {
        kind: HistoryKind::Prompt,
        text: "seeded prompt".to_owned(),
        timestamp: "2026-12-16T09:00:00Z".to_owned(),
    };
    for preserve_malformed in [true, false] {
        crate::ui::chat::history::append_operation_to_sidecar(
            &mut app,
            "Broken",
            vec![entry()],
            "Opened song \"Beta\"".to_owned(),
            &SessionState::fresh(),
            preserve_malformed,
        );
        assert_eq!(
            fs::read_to_string(sidecar_path(&directory, "Broken")).expect("bytes"),
            malformed,
            "malformed previous sidecar stays byte-preserved"
        );
    }
}
