//! Operation summaries for active-changing file operations (ticket
//! 10): the summary appends to the pre-operation bound sidecar before
//! any move/reset/rebind, so overwrite-existing Save As keeps its
//! summary with the old song, delete-open's summary is removed with
//! the sidecar, and rename-open's summary moves with it. A brand-new
//! carried Save As instead records live into the carried target (see
//! [`super::chat_save_as_carry`]). Recording and exclusion cases live
//! in [`super::chat_operation_summaries`], whose helpers this module
//! reuses.

use std::fs;

use super::chat_history::{discard, file_entries, memory_history, saved_app, send, sidecar_path};
use super::chat_operation_summaries::{api, file_prompt_op, prompt_op};
use super::seed_song;
use crate::ui::operations::{ConfirmFlags, OperationRequest};

#[test]
fn api_brand_new_save_as_summary_records_live_in_the_carried_target() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    send(&mut app, "save it elsewhere");

    api(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );

    assert_eq!(app.filename(), Some("Beta"));
    assert!(
        app.chat.run.is_running(),
        "the carried Save As does not stop the run"
    );
    assert_eq!(
        memory_history(&app),
        prompt_op("save it elsewhere", &["Saved song as \"Beta\""]),
        "the conversation carries to the new binding"
    );
    assert_eq!(
        file_entries(&directory, "Beta"),
        file_prompt_op("save it elsewhere", &["Saved song as \"Beta\""]),
        "the summary records live into the target's carried sidecar"
    );
    assert!(
        !sidecar_path(&directory, "Alpha").exists(),
        "the source sidecar moved to the target"
    );
}

#[test]
fn api_save_as_onto_an_existing_target_resets_its_sidecar() {
    let (directory, mut app, handle) = saved_app("Alpha");
    seed_song(directory.path(), "Beta");
    fs::write(
        sidecar_path(&directory, "Beta"),
        r#"{"version":1,"entries":[{"kind":"prompt","text":"old beta prompt","timestamp":"2026-01-01T00:00:00Z"}]}"#,
    )
    .expect("seed beta sidecar");
    send(&mut app, "save it elsewhere");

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

    assert_eq!(app.filename(), Some("Beta"));
    assert!(
        !app.chat.run.is_running(),
        "overwrite-existing Save As stops the active run"
    );
    assert_eq!(handle.borrow().stops, 1, "the run was stopped exactly once");
    assert!(
        memory_history(&app).is_empty(),
        "Beta's stale history is reset, never adopted"
    );
    assert!(
        !sidecar_path(&directory, "Beta").exists(),
        "the target's old sidecar was removed by the reset"
    );
    assert_eq!(
        file_entries(&directory, "Alpha"),
        file_prompt_op("save it elsewhere", &["Saved song as \"Beta\""]),
        "the overwrite summary still stays with the old song"
    );
}

#[test]
fn api_delete_open_summary_is_removed_with_the_sidecar() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    send(&mut app, "delete it");

    api(
        &mut app,
        OperationRequest::DeleteSong {
            name: "Alpha".to_owned(),
            flags: ConfirmFlags::confirmed(),
        },
    );

    assert_eq!(app.filename(), None, "the binding cleared");
    assert!(
        !sidecar_path(&directory, "Alpha").exists(),
        "the summary left with the deleted sidecar"
    );
    assert!(memory_history(&app).is_empty());
}

#[test]
fn api_rename_open_summary_moves_with_the_song() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    send(&mut app, "rename it");

    api(
        &mut app,
        OperationRequest::RenameSong {
            name: "Alpha".to_owned(),
            new_name: "AlphaRenamed".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );

    assert_eq!(app.filename(), Some("AlphaRenamed"));
    assert!(
        !sidecar_path(&directory, "Alpha").exists(),
        "old sidecar moved"
    );
    let expected = prompt_op("rename it", &["Renamed song \"Alpha\" to \"AlphaRenamed\""]);
    assert_eq!(memory_history(&app), expected, "the conversation continues");
    assert_eq!(
        file_entries(&directory, "AlphaRenamed"),
        file_prompt_op("rename it", &["Renamed song \"Alpha\" to \"AlphaRenamed\""]),
        "the summary moved with the sidecar"
    );
}

#[test]
fn api_open_summary_stays_with_the_previous_song() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    seed_song(directory.path(), "Beta");
    send(&mut app, "switch songs");

    api(
        &mut app,
        OperationRequest::OpenSong {
            name: "Beta".to_owned(),
            flags: discard(),
        },
    );

    assert_eq!(app.filename(), Some("Beta"));
    assert!(!app.chat.run.is_running(), "opening stops the run");
    assert!(
        memory_history(&app).is_empty(),
        "Beta's fresh conversation loads instead"
    );
    assert_eq!(
        file_entries(&directory, "Alpha"),
        file_prompt_op("switch songs", &["Opened song \"Beta\""]),
        "the summary stays with the song the run was bound to"
    );
    assert!(!sidecar_path(&directory, "Beta").exists());
}

#[test]
fn api_new_song_summary_stays_with_the_previous_song() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    send(&mut app, "start over");

    api(&mut app, OperationRequest::NewSong { flags: discard() });

    assert_eq!(app.filename(), None);
    assert!(memory_history(&app).is_empty());
    assert_eq!(
        file_entries(&directory, "Alpha"),
        file_prompt_op("start over", &["Created a new song"])
    );
}

#[test]
fn api_rename_and_delete_of_other_songs_record_in_the_bound_history() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    seed_song(directory.path(), "Beta");
    send(&mut app, "tidy the folder");

    api(
        &mut app,
        OperationRequest::RenameSong {
            name: "Beta".to_owned(),
            new_name: "BetaRenamed".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );
    api(
        &mut app,
        OperationRequest::DeleteSong {
            name: "BetaRenamed".to_owned(),
            flags: ConfirmFlags::confirmed(),
        },
    );

    assert_eq!(app.filename(), Some("Alpha"), "the binding never moved");
    assert!(app.chat.run.is_running(), "the run continues");
    let operations = [
        "Renamed song \"Beta\" to \"BetaRenamed\"",
        "Deleted song \"BetaRenamed\"",
    ];
    assert_eq!(
        memory_history(&app),
        prompt_op("tidy the folder", &operations)
    );
    assert_eq!(
        file_entries(&directory, "Alpha"),
        file_prompt_op("tidy the folder", &operations)
    );
}
