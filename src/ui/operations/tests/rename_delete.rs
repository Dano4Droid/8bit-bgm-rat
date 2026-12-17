//! Song rename/delete seam tests: binding transitions, overwrite/confirm
//! flags, traversal rejection and no-op semantics.

use super::{app_with_pattern, overwrite_flag, seed_song_file};
use crate::storage::song_path;
use crate::ui::operations::{ConfirmFlags, FileOutput, OperationOutput, OperationRequest, execute};

#[test]
fn rename_song_moves_the_file_and_updates_only_the_open_binding() {
    let (directory, mut app, _id) = app_with_pattern();
    seed_song_file(directory.path(), &app, "Other");
    assert!(app.save_to("Open", None));
    let before = app.song.clone();

    // Renaming another song leaves the open document and binding alone.
    let output = execute(
        &mut app,
        OperationRequest::RenameSong {
            name: "Other".to_owned(),
            new_name: "Moved".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("rename other");
    assert!(!song_path(directory.path(), "Other").exists());
    assert!(song_path(directory.path(), "Moved").exists());
    assert_eq!(app.filename, Some("Open".to_owned()));
    assert_eq!(app.song, before);
    let OperationOutput::File(FileOutput::SongRenamed {
        previous_name,
        name,
        changed,
        was_open,
    }) = &output
    else {
        panic!("expected a rename result, got {output:?}");
    };
    assert_eq!(previous_name, "Other");
    assert_eq!(name, "Moved");
    assert!(*changed && !was_open);
    assert_eq!(
        output.summary().as_deref(),
        Some("Renamed song \"Other\" to \"Moved\"")
    );

    // Renaming the open song updates the binding, not the document or dirty.
    app.mark_edited();
    execute(
        &mut app,
        OperationRequest::RenameSong {
            name: "Open".to_owned(),
            new_name: "Renamed".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("rename open");
    assert_eq!(app.filename, Some("Renamed".to_owned()));
    assert_eq!(app.song, before, "document content untouched by rename");
    assert!(app.dirty, "dirty state untouched by rename");
    assert!(song_path(directory.path(), "Renamed").exists());
}

#[test]
fn rename_song_needs_overwrite_for_an_existing_target_and_noops_on_same_name() {
    let (directory, mut app, _id) = app_with_pattern();
    seed_song_file(directory.path(), &app, "Source");
    seed_song_file(directory.path(), &app, "Target");
    let target_bytes = std::fs::read(song_path(directory.path(), "Target")).expect("target");

    let error = execute(
        &mut app,
        OperationRequest::RenameSong {
            name: "Source".to_owned(),
            new_name: "Target".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("existing target needs overwrite");
    assert_eq!(error.code(), "confirmation_needed");
    assert!(song_path(directory.path(), "Source").exists());
    assert_eq!(
        std::fs::read(song_path(directory.path(), "Target")).expect("target"),
        target_bytes
    );

    execute(
        &mut app,
        OperationRequest::RenameSong {
            name: "Source".to_owned(),
            new_name: "Target".to_owned(),
            flags: overwrite_flag(),
        },
    )
    .expect("overwrite flag permits replacement");
    assert!(!song_path(directory.path(), "Source").exists());
    assert!(song_path(directory.path(), "Target").exists());

    let output = execute(
        &mut app,
        OperationRequest::RenameSong {
            name: "Target".to_owned(),
            new_name: "Target".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("same-name rename is a no-op");
    assert_eq!(output.summary(), None);
    assert!(song_path(directory.path(), "Target").exists());
}

#[test]
fn rename_song_rejects_missing_sources_and_traversal_targets() {
    let (directory, mut app, _id) = app_with_pattern();
    seed_song_file(directory.path(), &app, "Source");

    let error = execute(
        &mut app,
        OperationRequest::RenameSong {
            name: "Missing".to_owned(),
            new_name: "New".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("missing source");
    assert_eq!(error.code(), "not_found");

    for bad in ["../evil", "a/b", r"a\b"] {
        let error = execute(
            &mut app,
            OperationRequest::RenameSong {
                name: "Source".to_owned(),
                new_name: bad.to_owned(),
                flags: overwrite_flag(),
            },
        )
        .expect_err("traversal target must refuse");
        assert_eq!(error.code(), "validation_failed", "{bad:?}");
    }
    assert!(song_path(directory.path(), "Source").exists());
}

#[test]
fn delete_song_needs_confirm_and_clears_only_the_open_binding() {
    let (directory, mut app, _id) = app_with_pattern();
    seed_song_file(directory.path(), &app, "Other");
    assert!(app.save_to("Open", None));
    let before = app.song.clone();

    let error = execute(
        &mut app,
        OperationRequest::DeleteSong {
            name: "Other".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("delete without confirm must refuse");
    assert_eq!(error.code(), "confirmation_needed");
    assert!(song_path(directory.path(), "Other").exists());

    let output = execute(
        &mut app,
        OperationRequest::DeleteSong {
            name: "Other".to_owned(),
            flags: ConfirmFlags::confirmed(),
        },
    )
    .expect("confirmed delete of another song");
    assert!(!song_path(directory.path(), "Other").exists());
    assert_eq!(app.filename, Some("Open".to_owned()));
    assert_eq!(app.song, before);
    assert!(!app.dirty);
    assert_eq!(output.summary().as_deref(), Some("Deleted song \"Other\""));

    // Deleting the open song leaves the document open, untitled and unsaved.
    execute(
        &mut app,
        OperationRequest::DeleteSong {
            name: "Open".to_owned(),
            flags: ConfirmFlags::confirmed(),
        },
    )
    .expect("confirmed delete of the open song");
    assert!(!song_path(directory.path(), "Open").exists());
    assert_eq!(app.filename, None);
    assert_eq!(app.song, before, "document stays open");
    assert!(app.dirty, "untitled document is unsaved");

    let error = execute(
        &mut app,
        OperationRequest::DeleteSong {
            name: "Open".to_owned(),
            flags: ConfirmFlags::confirmed(),
        },
    )
    .expect_err("already gone");
    assert_eq!(error.code(), "not_found");
}

#[test]
fn delete_song_validates_the_name_before_confirm_or_filesystem() {
    let (_directory, mut app, _id) = app_with_pattern();
    let error = execute(
        &mut app,
        OperationRequest::DeleteSong {
            name: "../evil".to_owned(),
            flags: ConfirmFlags::confirmed(),
        },
    )
    .expect_err("traversal must refuse");
    assert_eq!(error.code(), "validation_failed");
}

#[test]
fn rename_onto_the_bound_name_is_refused_even_with_overwrite() {
    let (directory, mut app, _id) = app_with_pattern();
    seed_song_file(directory.path(), &app, "Other");
    assert!(app.save_to("Bound", None));
    let bound_bytes = std::fs::read(song_path(directory.path(), "Bound")).expect("bound");

    let error = execute(
        &mut app,
        OperationRequest::RenameSong {
            name: "Other".to_owned(),
            new_name: "Bound".to_owned(),
            flags: overwrite_flag(),
        },
    )
    .expect_err("renaming onto the open song must refuse");
    assert_eq!(error.code(), "validation_failed", "{error}");
    assert!(song_path(directory.path(), "Other").exists());
    assert_eq!(
        std::fs::read(song_path(directory.path(), "Bound")).expect("bound"),
        bound_bytes,
        "the bound file keeps its content"
    );
    assert_eq!(app.filename, Some("Bound".to_owned()));
}

#[cfg(windows)]
#[test]
fn binding_comparisons_ignore_case_on_the_windows_filesystem() {
    let (directory, mut app, _id) = app_with_pattern();
    assert!(app.save_to("Open", None));

    // A case-only rename of the bound song rebinds without losing the file.
    let output = execute(
        &mut app,
        OperationRequest::RenameSong {
            name: "Open".to_owned(),
            new_name: "open".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("case-only rename");
    assert_eq!(
        output.summary().as_deref(),
        Some("Renamed song \"Open\" to \"open\"")
    );
    assert_eq!(app.filename, Some("open".to_owned()));
    assert!(song_path(directory.path(), "open").exists());

    // Deleting by a differently-cased name still clears the binding.
    let output = execute(
        &mut app,
        OperationRequest::DeleteSong {
            name: "OPEN".to_owned(),
            flags: ConfirmFlags::confirmed(),
        },
    )
    .expect("case-insensitive delete of the bound song");
    let OperationOutput::File(FileOutput::SongDeleted { was_open, .. }) = output else {
        panic!("expected a delete result, got {output:?}");
    };
    assert!(was_open);
    assert_eq!(app.filename, None);
    assert!(app.dirty);
}

#[test]
fn rename_song_non_ascii_case_only_rename_moves_the_file_without_overwrite() {
    let (directory, mut app, _id) = app_with_pattern();
    seed_song_file(directory.path(), &app, "Änthem");

    let output = execute(
        &mut app,
        OperationRequest::RenameSong {
            name: "Änthem".to_owned(),
            new_name: "änthem".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("non-ASCII case-only rename needs no overwrite flag");

    assert!(song_path(directory.path(), "änthem").is_file());
    let OperationOutput::File(FileOutput::SongRenamed { changed, .. }) = &output else {
        panic!("expected a rename result, got {output:?}");
    };
    assert!(*changed);
}
