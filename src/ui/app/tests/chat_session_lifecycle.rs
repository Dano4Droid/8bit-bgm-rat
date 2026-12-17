//! Per-song session isolation across file operations (ticket 04 of
//! Chat Session Resume): rename/Save As/New/delete/plain-save
//! lifecycle transitions with real temporary sidecars. Clear-reset
//! and blocked-sidecar cases live in
//! [`super::chat_session_lifecycle_reset`]; previous-song
//! operation-summary appends in
//! [`super::chat_session_lifecycle_summaries`]. Shared helpers live
//! in the sibling `chat_session_*` and `chat_history` modules; the
//! fake runner stands in for omp.

use std::fs;

use tempfile::TempDir;

use super::chat::is_canonical_uuid;
use super::chat_history::{discard, run, saved_app, send_and_finish, sidecar_path};
use super::chat_session_box::{
    SESSION_ALPHA, SESSION_BETA, back_to_input, session_box_text, set_box,
};
use super::chat_session_disabled::{ctrl_r, disabled_shown, sidecar_json};
use super::seed_song;
use crate::ui::App;
use crate::ui::operations::{ConfirmFlags, OperationRequest};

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

#[test]
fn rename_open_moves_the_session_fields_and_keeps_the_draft() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    seed_session_sidecar(
        &directory,
        "Alpha",
        &format!(r#""omp_session_id":"{SESSION_ALPHA}""#),
    );
    open_saved(&mut app, "Alpha");
    set_box(&mut app, "drafty");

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
    assert!(!sidecar_path(&directory, "Alpha").exists(), "sidecar moved");
    let value = sidecar_json(&directory, "AlphaRenamed");
    assert_eq!(value["omp_session_id"], SESSION_ALPHA);
    assert!(
        value["session_disabled"].is_null(),
        "the moved file keeps its missing flag (enabled) verbatim"
    );

    // Disabling (which abandons the invalid draft and persists
    // immediately) then renaming again moves the disabled flag too.
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app));
    assert_eq!(session_box_text(&mut app), SESSION_ALPHA);
    run(
        &mut app,
        OperationRequest::RenameSong {
            name: "AlphaRenamed".to_owned(),
            new_name: "AlphaMoved".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );
    assert_eq!(session_box_text(&mut app), SESSION_ALPHA);
    assert!(
        disabled_shown(&mut app),
        "disabled state moved with the song"
    );
    let value = sidecar_json(&directory, "AlphaMoved");
    assert_eq!(value["omp_session_id"], SESSION_ALPHA);
    assert_eq!(value["session_disabled"], true);
    assert!(
        !sidecar_path(&directory, "AlphaRenamed").exists(),
        "sidecar moved again"
    );
}

#[test]
fn rename_another_song_moves_its_session_fields_without_touching_the_open_binding() {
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
    back_to_input(&mut app);

    run(
        &mut app,
        OperationRequest::RenameSong {
            name: "Beta".to_owned(),
            new_name: "Gamma".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );
    assert!(!sidecar_path(&directory, "Beta").exists());
    let value = sidecar_json(&directory, "Gamma");
    assert_eq!(value["omp_session_id"], SESSION_BETA);
    assert_eq!(value["session_disabled"], true);
    assert_eq!(app.filename(), Some("Alpha"));
    assert_eq!(
        session_box_text(&mut app),
        "drafty",
        "the open binding's draft is untouched"
    );
    assert_eq!(
        sidecar_json(&directory, "Alpha")["omp_session_id"],
        SESSION_ALPHA,
        "the open song's stored session is untouched"
    );

    // The renamed song reopens with its moved session state.
    open_saved(&mut app, "Gamma");
    assert_eq!(session_box_text(&mut app), SESSION_BETA);
    assert!(disabled_shown(&mut app));
}

#[test]
fn save_as_onto_an_existing_name_resets_to_a_fresh_enabled_session() {
    let (directory, mut app, handle) = saved_app("Alpha");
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
    assert!(disabled_shown(&mut app));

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
    let shown = session_box_text(&mut app);
    assert!(is_canonical_uuid(&shown), "fresh target id: {shown}");
    assert_ne!(shown, SESSION_ALPHA, "the source id is never copied");
    assert_ne!(shown, SESSION_BETA, "the target's old id is reset");
    assert!(!disabled_shown(&mut app), "the target starts enabled");
    assert!(
        !sidecar_path(&directory, "Beta").exists(),
        "no target sidecar until the first history save"
    );
    let source = sidecar_json(&directory, "Alpha");
    assert_eq!(source["omp_session_id"], SESSION_ALPHA);
    assert_eq!(source["session_disabled"], true);

    send_and_finish(&mut app, &handle, "beta fresh start");
    let value = sidecar_json(&directory, "Beta");
    assert_eq!(value["omp_session_id"], shown);
    assert_eq!(value["session_disabled"], false);
}

#[test]
fn plain_save_keeps_the_session_state_and_the_draft() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    seed_session_sidecar(
        &directory,
        "Alpha",
        &format!(r#""omp_session_id":"{SESSION_ALPHA}""#),
    );
    open_saved(&mut app, "Alpha");
    set_box(&mut app, "drafty");

    assert!(app.save_to("Alpha", None), "plain save");
    assert_eq!(session_box_text(&mut app), "drafty", "draft kept");
    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(value["omp_session_id"], SESSION_ALPHA);
    assert!(
        value["session_disabled"].is_null(),
        "plain save rewrites no sidecar; the draft is never persisted"
    );

    // With the toggle persisted, a plain save keeps id + flag too.
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app));
    assert!(app.save_to("Alpha", None), "plain save while disabled");
    assert_eq!(session_box_text(&mut app), SESSION_ALPHA);
    assert!(disabled_shown(&mut app), "disabled state kept");
    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(value["omp_session_id"], SESSION_ALPHA);
    assert_eq!(value["session_disabled"], true);
}

#[test]
fn new_and_delete_drop_the_binding_and_its_session_state() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    assert!(app.save_to("Beta", None), "Beta song file exists");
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
    assert!(disabled_shown(&mut app));

    // New drops Alpha's binding: fresh enabled state in memory, while
    // Alpha's sidecar file itself is untouched on disk.
    run(&mut app, OperationRequest::NewSong { flags: discard() });
    assert_eq!(app.filename(), None);
    let shown = session_box_text(&mut app);
    assert!(is_canonical_uuid(&shown), "fresh id: {shown}");
    assert_ne!(shown, SESSION_ALPHA);
    assert!(!disabled_shown(&mut app), "the untitled binding is enabled");
    assert_eq!(
        sidecar_json(&directory, "Alpha")["omp_session_id"],
        SESSION_ALPHA,
        "New does not delete the previous song's sidecar"
    );
    open_saved(&mut app, "Alpha");
    assert_eq!(session_box_text(&mut app), SESSION_ALPHA);
    assert!(disabled_shown(&mut app), "reopening restores Alpha's state");

    // Deleting another song removes its sidecar and leaves the open
    // binding's session state untouched.
    run(
        &mut app,
        OperationRequest::DeleteSong {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::confirmed(),
        },
    );
    assert!(!sidecar_path(&directory, "Beta").exists());
    assert_eq!(session_box_text(&mut app), SESSION_ALPHA);
    assert!(disabled_shown(&mut app));

    // Deleting the open song removes its sidecar and drops the state.
    run(
        &mut app,
        OperationRequest::DeleteSong {
            name: "Alpha".to_owned(),
            flags: ConfirmFlags::confirmed(),
        },
    );
    assert!(!sidecar_path(&directory, "Alpha").exists());
    assert_eq!(app.filename(), None);
    let shown = session_box_text(&mut app);
    assert!(is_canonical_uuid(&shown), "fresh id: {shown}");
    assert_ne!(shown, SESSION_ALPHA);
    assert!(!disabled_shown(&mut app));
}
