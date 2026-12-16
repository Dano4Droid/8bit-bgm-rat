//! Chat history sidecar file-lifecycle hooks at the app seam: rename
//! moves, delete removes, Save As resets — for the open song and for
//! songs that are not open. Shared chat helpers live in
//! [`super::chat_history`].

use std::fs;

use super::chat_history::{
    discard, file_entries, frame_text, memory_history, run, saved_app, send, send_and_finish,
    sidecar_path,
};
use crate::ui::chat::runner::ChatEvent;
use crate::ui::chat::state::HistoryKind;
use crate::ui::operations::{ConfirmFlags, OperationRequest, execute};

#[test]
fn renaming_the_open_song_moves_its_sidecar_and_keeps_the_conversation() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send_and_finish(&mut app, &handle, "alpha prompt");

    run(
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
    assert_eq!(
        file_entries(&directory, "AlphaRenamed"),
        [("prompt".to_owned(), "alpha prompt".to_owned())],
        "history followed the song"
    );
    assert_eq!(memory_history(&app).len(), 1, "conversation intact");
    assert_eq!(
        app.chat.bound_filename.as_deref(),
        Some("AlphaRenamed"),
        "chat binding followed"
    );

    // New appends go to the renamed sidecar.
    send_and_finish(&mut app, &handle, "after rename");
    assert_eq!(file_entries(&directory, "AlphaRenamed").len(), 2);
}

#[test]
fn renaming_the_open_song_while_running_stops_the_run() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send(&mut app, "work in progress");
    assert_eq!(handle.borrow().stops, 0, "run is live");

    run(
        &mut app,
        OperationRequest::RenameSong {
            name: "Alpha".to_owned(),
            new_name: "AlphaRenamed".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );
    // The binding changed, so the run stops like on any song switch —
    // but the conversation itself carries over to the new name.
    assert_eq!(handle.borrow().stops, 1, "rename stopped the run");
    let text = frame_text(&mut app);
    assert!(text.contains("interrupted"), "{text}");
    assert!(
        text.contains("work in progress"),
        "conversation kept: {text}"
    );
    assert_eq!(
        file_entries(&directory, "AlphaRenamed"),
        [("prompt".to_owned(), "work in progress".to_owned())]
    );

    // Late events from the stopped run are dropped, not persisted
    // under the new name.
    handle.borrow().emit(ChatEvent::MessageEnd {
        text: "late reply".into(),
    });
    let _ = frame_text(&mut app);
    assert_eq!(
        memory_history(&app),
        [(HistoryKind::Prompt, "work in progress".to_owned())]
    );

    send_and_finish(&mut app, &handle, "after rename");
    assert_eq!(file_entries(&directory, "AlphaRenamed").len(), 2);
}

#[test]
fn renaming_another_song_moves_its_sidecar_without_touching_the_open_chat() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send_and_finish(&mut app, &handle, "alpha prompt");
    run(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );
    send_and_finish(&mut app, &handle, "beta prompt");
    run(
        &mut app,
        OperationRequest::OpenSong {
            name: "Alpha".to_owned(),
            flags: discard(),
        },
    );

    run(
        &mut app,
        OperationRequest::RenameSong {
            name: "Beta".to_owned(),
            new_name: "Gamma".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );
    assert!(!sidecar_path(&directory, "Beta").exists());
    assert_eq!(
        file_entries(&directory, "Gamma"),
        [("prompt".to_owned(), "beta prompt".to_owned())]
    );
    assert_eq!(
        memory_history(&app),
        [(HistoryKind::Prompt, "alpha prompt".to_owned())],
        "the open conversation is untouched"
    );
    let text = frame_text(&mut app);
    assert!(
        text.contains("alpha prompt") && !text.contains("beta prompt"),
        "{text}"
    );
}

#[test]
fn deleting_a_song_removes_its_sidecar_open_or_not() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send_and_finish(&mut app, &handle, "alpha prompt");
    run(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );
    send_and_finish(&mut app, &handle, "beta prompt");
    run(
        &mut app,
        OperationRequest::OpenSong {
            name: "Alpha".to_owned(),
            flags: discard(),
        },
    );

    // Non-open delete: sidecar gone, open conversation untouched.
    run(
        &mut app,
        OperationRequest::DeleteSong {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::confirmed(),
        },
    );
    assert!(!directory.path().join("Beta.bgmrat").exists());
    assert!(
        !sidecar_path(&directory, "Beta").exists(),
        "no orphan history"
    );
    assert_eq!(memory_history(&app).len(), 1, "Alpha chat intact");

    // Open-song delete: binding cleared, sidecar gone, chat disabled.
    run(
        &mut app,
        OperationRequest::DeleteSong {
            name: "Alpha".to_owned(),
            flags: ConfirmFlags::confirmed(),
        },
    );
    assert!(!directory.path().join("Alpha.bgmrat").exists());
    assert!(!sidecar_path(&directory, "Alpha").exists());
    assert_eq!(app.filename(), None, "binding cleared, song stays untitled");
    assert!(
        app.chat.history.is_empty(),
        "conversation cleared with the binding"
    );
    assert!(frame_text(&mut app).contains("save the song first"));

    send(&mut app, "anyone?");
    assert_eq!(
        handle.borrow().prompts,
        ["alpha prompt", "beta prompt"],
        "disabled chat sends nothing"
    );
}

#[test]
fn save_as_resets_the_target_sidecar_and_never_copies_history() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send_and_finish(&mut app, &handle, "alpha prompt");
    run(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );
    send_and_finish(&mut app, &handle, "beta prompt");
    assert_eq!(
        file_entries(&directory, "Beta"),
        [("prompt".to_owned(), "beta prompt".to_owned())]
    );

    run(
        &mut app,
        OperationRequest::OpenSong {
            name: "Alpha".to_owned(),
            flags: discard(),
        },
    );
    // Overwriting Beta: its old history is reset, Alpha's is not copied in.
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
    assert!(
        !sidecar_path(&directory, "Beta").exists(),
        "target sidecar reset"
    );
    assert!(
        app.chat.history.is_empty(),
        "fresh conversation for the new file"
    );
    assert_eq!(
        file_entries(&directory, "Alpha"),
        [("prompt".to_owned(), "alpha prompt".to_owned())],
        "Alpha's own sidecar is untouched on disk"
    );

    send_and_finish(&mut app, &handle, "fresh start");
    assert_eq!(
        file_entries(&directory, "Beta"),
        [("prompt".to_owned(), "fresh start".to_owned())],
        "neither old Beta history nor Alpha's survived into the new file"
    );
}

#[test]
fn a_failed_save_as_reset_never_adopts_the_targets_old_history() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send_and_finish(&mut app, &handle, "alpha prompt");
    // Beta exists as a song, and its sidecar path is a directory, so
    // resetting (removing) it fails.
    run(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );
    run(
        &mut app,
        OperationRequest::OpenSong {
            name: "Alpha".to_owned(),
            flags: discard(),
        },
    );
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
    assert_eq!(
        app.filename(),
        Some("Beta"),
        "the song itself saved and bound"
    );
    assert!(
        app.chat.history.is_empty(),
        "fresh conversation — the target's history was not adopted"
    );
    assert!(
        app.chat.sidecar_error.is_none(),
        "not blocked by the unreadable target either: {:?}",
        app.chat.sidecar_error
    );
}

#[test]
fn plain_save_onto_the_bound_name_keeps_the_conversation() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send_and_finish(&mut app, &handle, "keep me");
    app.mark_edited();
    assert!(app.save_to("Alpha", None), "plain save through the UI seam");

    assert_eq!(
        memory_history(&app),
        [(HistoryKind::Prompt, "keep me".to_owned())],
        "saving the same song does not reset its chat"
    );
    assert_eq!(
        file_entries(&directory, "Alpha"),
        [("prompt".to_owned(), "keep me".to_owned())]
    );
}
