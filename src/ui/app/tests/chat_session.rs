//! Per-song omp session id at the app seam: the header line, enabled
//! runner argv, sidecar session-field persistence, and restore/switch
//! behavior. The scripted fake runner stands in for omp; the real
//! runner's fake-binary seam lives in `chat::omp::tests_spawn`. Focus,
//! editing and the disabled toggle are covered by later tickets.

use std::fs;

use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use tempfile::TempDir;

use super::chat::{enabled_app, is_canonical_uuid, send};
use super::chat_history::{
    ALPHA_HISTORY, discard, frame_text, run, saved_app, send_and_finish, sidecar_path,
};
use super::press_with;
use crate::ui::App;
use crate::ui::operations::OperationRequest;
use crate::ui::screen::Tab;

const SHIFT_CTRL: KeyModifiers = KeyModifiers::CONTROL.union(KeyModifiers::SHIFT);

/// The session id shown in the rendered header, extracted from the frame.
fn header_session_id(app: &mut App) -> String {
    let text = frame_text(app);
    let start = text
        .find("Session id: ")
        .map(|index| index + "Session id: ".len())
        .unwrap_or_else(|| panic!("header lacks a Session id line:\n{text}"));
    let id = &text[start..start + 36];
    assert!(
        is_canonical_uuid(id),
        "header id is canonical: {id}\n{text}"
    );
    id.to_owned()
}

/// The parsed sidecar JSON for `name`.
fn sidecar_json(directory: &TempDir, name: &str) -> serde_json::Value {
    let raw = fs::read_to_string(sidecar_path(directory, name)).expect("sidecar readable");
    serde_json::from_str(&raw).expect("sidecar is plain JSON")
}

const SESSION_ALPHA: &str = "11111111-2222-4333-8444-555555555555";
const SESSION_BETA: &str = "66666666-7777-4888-8999-000000000000";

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

#[test]
fn header_shows_the_session_id_line_directly_beneath_the_title() {
    let (_directory, mut app, handle) = enabled_app();
    let shown = header_session_id(&mut app);

    // The session line sits immediately under the title line.
    let text = frame_text(&mut app);
    let lines: Vec<&str> = text.lines().collect();
    let title = lines
        .iter()
        .position(|line| line.contains("Enter sends"))
        .expect("title line rendered");
    assert!(
        lines[title + 1].contains(&format!("Session id: {shown}")),
        "session line directly beneath title:\n{}",
        lines[title + 1]
    );

    // And the id in the header is the id the enabled run resumes.
    send(&mut app, "resume me");
    let argv = &handle.borrow().argvs[0];
    assert_eq!(argv[4], "--session-id");
    assert_eq!(argv[5], shown, "run resumes the header session id");
}

#[test]
fn unsaved_song_header_still_shows_a_session_id_line() {
    let (_directory, mut app, _handle) = saved_app("Unsaved");
    app.new_song();
    app.set_tab(Tab::Chat);
    let shown = header_session_id(&mut app);
    assert!(is_canonical_uuid(&shown));
    assert!(frame_text(&mut app).contains("save the song first"));
}

#[test]
fn opening_chat_creates_no_sidecar_and_first_send_persists_both_session_fields() {
    let (directory, mut app, handle) = saved_app("Fresh");
    assert!(
        !sidecar_path(&directory, "Fresh").exists(),
        "opening Chat creates no sidecar by itself"
    );
    let shown = header_session_id(&mut app);
    assert!(is_canonical_uuid(&shown), "{shown}");

    send_and_finish(&mut app, &handle, "first words");
    let value = sidecar_json(&directory, "Fresh");
    assert_eq!(value["version"], 1);
    assert_eq!(
        value["omp_session_id"], shown,
        "first history save writes the in-memory session id"
    );
    assert_eq!(value["session_disabled"], false);
    let argv = &handle.borrow().argvs[0];
    assert_eq!(argv[4], "--session-id");
    assert_eq!(argv[5], shown, "the run resumed the persisted id");
}

#[test]
fn reopening_restores_the_stored_session_id_and_disabled_flag() {
    let (directory, mut app, handle) = saved_app("Alpha");
    seed_session_sidecar(
        &directory,
        "Alpha",
        &format!(r#""omp_session_id":"{SESSION_ALPHA}","session_disabled":true"#),
    );
    open_saved(&mut app, "Alpha");

    assert_eq!(header_session_id(&mut app), SESSION_ALPHA);
    let text = frame_text(&mut app);
    assert!(
        text.contains("(disabled — no session)"),
        "restored disabled state is visible: {text}"
    );

    // A disabled send stays stateless and history saves keep the
    // stored id/disabled flag verbatim.
    send_and_finish(&mut app, &handle, "stateless please");
    let argv = &handle.borrow().argvs[0];
    assert!(argv.iter().any(|part| part == "--no-session"), "{argv:?}");
    assert!(!argv.iter().any(|part| part == "--session-id"), "{argv:?}");
    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(value["omp_session_id"], SESSION_ALPHA);
    assert_eq!(value["session_disabled"], true);
}

#[test]
fn switching_songs_swaps_the_header_session_id_with_the_conversation() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    // Create Beta's song file first (saving under a new name would move
    // Alpha's sidecar with it); only then seed both sidecars.
    assert!(app.save_to("Beta", None), "Beta saves");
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
    assert_eq!(header_session_id(&mut app), SESSION_ALPHA);
    open_saved(&mut app, "Beta");
    assert_eq!(header_session_id(&mut app), SESSION_BETA);
    assert!(frame_text(&mut app).contains("(disabled — no session)"));
    open_saved(&mut app, "Alpha");
    assert_eq!(header_session_id(&mut app), SESSION_ALPHA);
}

#[test]
fn pre_feature_sidecar_without_session_fields_loads_fresh_and_persists_on_send() {
    let (directory, mut app, handle) = saved_app("Alpha");
    fs::write(sidecar_path(&directory, "Alpha"), ALPHA_HISTORY).expect("seed pre-feature sidecar");
    open_saved(&mut app, "Alpha");

    let shown = header_session_id(&mut app);
    assert!(
        is_canonical_uuid(&shown),
        "missing field yields a fresh canonical id in memory: {shown}"
    );
    send_and_finish(&mut app, &handle, "new prompt");
    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(value["omp_session_id"], shown);
    assert_eq!(value["session_disabled"], false);
}

#[test]
fn non_boolean_session_disabled_in_sidecar_is_malformed_preserved_and_blocked() {
    let (directory, mut app, handle) = saved_app("Broken");
    seed_session_sidecar(&directory, "Broken", r#""session_disabled":"yes""#);
    let seeded = fs::read(sidecar_path(&directory, "Broken")).expect("seeded bytes");
    open_saved(&mut app, "Broken");

    let text = frame_text(&mut app);
    assert!(text.contains("malformed"), "reported: {text}");
    let shown = header_session_id(&mut app);
    assert!(
        is_canonical_uuid(&shown),
        "fresh enabled id in memory: {shown}"
    );
    assert!(
        !text.contains("(disabled — no session)"),
        "malformed load shows enabled, not the bad flag: {text}"
    );

    send(&mut app, "hello?");
    assert!(handle.borrow().prompts.is_empty(), "sending blocked");
    assert_eq!(
        fs::read(sidecar_path(&directory, "Broken")).expect("file preserved"),
        seeded,
        "malformed bytes stay untouched"
    );
}

#[test]
fn clear_chat_resets_the_session_to_a_fresh_enabled_id() {
    let (directory, mut app, handle) = saved_app("Alpha");
    seed_session_sidecar(
        &directory,
        "Alpha",
        &format!(r#""omp_session_id":"{SESSION_ALPHA}","session_disabled":true"#),
    );
    open_saved(&mut app, "Alpha");
    assert_eq!(header_session_id(&mut app), SESSION_ALPHA);

    // Clear confirms (the sidecar exists); focus falls on Cancel, so the
    // confirm choice is one Left, then Enter.
    press_with(&mut app, KeyCode::Char('X'), SHIFT_CTRL);
    assert!(
        app.dialog.is_some(),
        "clear confirms over an existing sidecar"
    );
    super::press(&mut app, KeyCode::Left);
    super::press(&mut app, KeyCode::Enter);
    assert!(
        !sidecar_path(&directory, "Alpha").exists(),
        "sidecar removed"
    );

    let shown = header_session_id(&mut app);
    assert_ne!(shown, SESSION_ALPHA, "clear mints a fresh session id");
    assert!(is_canonical_uuid(&shown));
    assert!(
        !frame_text(&mut app).contains("(disabled — no session)"),
        "clear re-enables the session"
    );

    // The next send persists the fresh enabled state, never resurrecting
    // the cleared conversation's id or disabled flag.
    send_and_finish(&mut app, &handle, "after clear");
    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(value["omp_session_id"], shown);
    assert_eq!(value["session_disabled"], false);
    let argv = &handle.borrow().argvs[0];
    assert_eq!(argv[4], "--session-id");
    assert_eq!(argv[5], shown);
}

#[test]
fn invalid_session_id_in_sidecar_is_malformed_preserved_and_blocked() {
    let (directory, mut app, handle) = saved_app("Broken");
    seed_session_sidecar(&directory, "Broken", r#""omp_session_id":"not-a-uuid""#);
    let seeded = fs::read(sidecar_path(&directory, "Broken")).expect("seeded bytes");
    open_saved(&mut app, "Broken");

    let text = frame_text(&mut app);
    assert!(text.contains("malformed"), "reported: {text}");
    // The header shows a fresh enabled UUID in memory, never the bad text.
    let shown = header_session_id(&mut app);
    assert!(is_canonical_uuid(&shown), "{shown}");
    assert_ne!(shown, "not-a-uuid");

    send(&mut app, "hello?");
    assert!(handle.borrow().prompts.is_empty(), "sending blocked");
    assert_eq!(
        fs::read(sidecar_path(&directory, "Broken")).expect("file preserved"),
        seeded,
        "malformed bytes stay untouched"
    );
}
