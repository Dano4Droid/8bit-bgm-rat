//! Song file-operation seam tests: confirm flags, binding transitions,
//! path validation, atomic writes and summaries for the FO family.

use super::{app_with_pattern, assert_no_temp_files, discard_flag, overwrite_flag, seed_song_file};
use crate::storage::{load_song, song_path};
use crate::ui::operations::{
    ConfirmFlags, OperationClass, OperationRequest, execute, validate_file_name,
};
use crate::ui::screen::Tab;

#[test]
fn file_requests_carry_their_classification_and_operation_name() {
    let cases = [
        (
            OperationRequest::NewSong {
                flags: ConfirmFlags::none(),
            },
            "new_song",
        ),
        (
            OperationRequest::OpenSong {
                name: "Demo".to_owned(),
                flags: ConfirmFlags::none(),
            },
            "open_song",
        ),
        (OperationRequest::SaveSong, "save_song"),
        (
            OperationRequest::SaveSongAs {
                name: "Demo".to_owned(),
                flags: ConfirmFlags::none(),
            },
            "save_song_as",
        ),
        (
            OperationRequest::RenameSong {
                name: "Demo".to_owned(),
                new_name: "Other".to_owned(),
                flags: ConfirmFlags::none(),
            },
            "rename_song",
        ),
        (
            OperationRequest::DeleteSong {
                name: "Demo".to_owned(),
                flags: ConfirmFlags::none(),
            },
            "delete_song",
        ),
    ];
    for (request, name) in cases {
        assert_eq!(
            request.classification(),
            OperationClass::FileOperation,
            "{name}"
        );
        assert_eq!(request.name(), name);
    }
}

#[test]
fn song_file_names_reject_traversal_and_unsafe_components_only() {
    for valid in ["Demo", "my.song", "café", "Song (1)", "a..b"] {
        assert!(validate_file_name(valid).is_ok(), "{valid:?} must pass");
    }
    let too_long = "a".repeat(300);
    for invalid in [
        "",
        "   ",
        " leading",
        "trailing ",
        "a/b",
        r"a\b",
        "..",
        ".",
        "bad:name",
        "bad*name",
        "tab\tname",
        "trailingdot.",
        "CON",
        "con.txt",
        too_long.as_str(),
    ] {
        let error = validate_file_name(invalid).expect_err("must reject");
        assert_eq!(error.code(), "validation_failed", "{invalid:?}");
    }
}

#[test]
fn new_song_over_dirty_needs_discard_and_rebinds_when_supplied() {
    let (directory, mut app, _id) = app_with_pattern();
    assert!(app.save_to("First", None));
    app.mark_edited();
    let before = app.song.clone();

    let error = execute(
        &mut app,
        OperationRequest::NewSong {
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("dirty new without discard must refuse");
    assert_eq!(error.code(), "confirmation_needed");
    assert_eq!(app.song, before, "refused new changes nothing");
    assert_eq!(app.filename, Some("First".to_owned()));
    assert!(app.dirty);

    let output = execute(
        &mut app,
        OperationRequest::NewSong {
            flags: discard_flag(),
        },
    )
    .expect("discard permits new");
    assert_eq!(app.filename, None);
    assert!(!app.dirty);
    assert!(app.undo.is_empty() && app.redo.is_empty());
    assert_eq!(output.summary().as_deref(), Some("Created a new song"));
    assert!(
        directory.path().join("First.bgmrat").exists(),
        "old file stays"
    );
}

#[test]
fn open_song_over_dirty_needs_discard_and_swaps_the_binding() {
    let (directory, mut app, _id) = app_with_pattern();
    seed_song_file(directory.path(), &app, "Other");
    assert!(app.save_to("First", None));
    app.mark_edited();
    app.set_tab(Tab::Files);
    let before = app.song.clone();

    let error = execute(
        &mut app,
        OperationRequest::OpenSong {
            name: "Other".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("dirty open without discard must refuse");
    assert_eq!(error.code(), "confirmation_needed");
    assert_eq!(app.song, before);
    assert_eq!(app.filename, Some("First".to_owned()));
    assert!(app.dirty);

    let output = execute(
        &mut app,
        OperationRequest::OpenSong {
            name: "Other".to_owned(),
            flags: discard_flag(),
        },
    )
    .expect("discard permits open");
    assert_eq!(app.filename, Some("Other".to_owned()));
    assert!(!app.dirty);
    assert_eq!(
        app.song,
        load_song(&song_path(directory.path(), "Other")).ok()
    );
    assert_eq!(output.summary().as_deref(), Some("Opened song \"Other\""));
    assert_eq!(
        app.tab(),
        Tab::Files,
        "tab switching stays a UI-handler effect"
    );
}

#[test]
fn open_song_rejects_missing_and_traversal_without_touching_the_document() {
    let (directory, mut app, _id) = app_with_pattern();
    assert!(app.save_to("First", None));
    let before = app.song.clone();

    let error = execute(
        &mut app,
        OperationRequest::OpenSong {
            name: "Missing".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("missing song");
    assert_eq!(error.code(), "not_found");

    for bad in ["../evil", "a/b", r"a\b", ".."] {
        let error = execute(
            &mut app,
            OperationRequest::OpenSong {
                name: bad.to_owned(),
                flags: discard_flag(),
            },
        )
        .expect_err("traversal must refuse");
        assert_eq!(error.code(), "validation_failed", "{bad:?}");
    }
    assert_eq!(app.song, before);
    assert_eq!(app.filename, Some("First".to_owned()));
    assert!(!directory.path().join("evil.bgmrat").exists());
}

#[test]
fn open_song_can_open_a_historically_named_dotted_file() {
    let (directory, mut app, _id) = app_with_pattern();
    seed_song_file(directory.path(), &app, "my.song");

    execute(
        &mut app,
        OperationRequest::OpenSong {
            name: "my.song".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("a dotted stem listed from disk still opens");

    assert_eq!(app.filename, Some("my.song".to_owned()));

    // And the historical binding still saves: plain save, and save-as onto
    // its own bound name, neither of which re-validates the creation name.
    app.mark_edited();
    execute(&mut app, OperationRequest::SaveSong).expect("dotted binding saves");
    assert!(!app.dirty);
    app.mark_edited();
    execute(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "my.song".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("save-as onto the dotted bound name is a plain save");
    assert!(!app.dirty);
}

#[test]
fn save_song_requires_a_binding_and_clears_dirty_on_success() {
    let (directory, mut app, _id) = app_with_pattern();
    app.mark_edited();

    let error =
        execute(&mut app, OperationRequest::SaveSong).expect_err("untitled save must refuse");
    assert_eq!(error.code(), "validation_failed");
    assert!(error.message().contains("save_song_as"), "{error}");

    assert!(app.save_to("Bound", None));
    app.mark_edited();
    let output = execute(&mut app, OperationRequest::SaveSong).expect("bound save");
    assert!(!app.dirty);
    assert_eq!(
        load_song(&song_path(directory.path(), "Bound")).ok(),
        app.song
    );
    assert_eq!(output.summary().as_deref(), Some("Saved song \"Bound\""));
}

#[test]
fn a_refused_save_leaves_the_previous_file_byte_identical() {
    let (directory, mut app, _id) = app_with_pattern();
    assert!(app.save_to("Bound", None));
    let path = song_path(directory.path(), "Bound");
    let before_bytes = std::fs::read(&path).expect("seeded file");

    // An invalid document must fail save validation before any write.
    app.song.as_mut().expect("song").libraries.tones.clear();
    app.mark_edited();
    let error = execute(&mut app, OperationRequest::SaveSong).expect_err("invalid save");
    assert_eq!(error.code(), "io_error");
    assert!(error.message().contains("tones"), "{error}");
    assert_eq!(
        std::fs::read(&path).expect("file still there"),
        before_bytes
    );
    assert!(app.dirty, "a refused save keeps the dirty flag");
    assert_no_temp_files(directory.path());
}

#[test]
fn save_song_as_binds_and_needs_overwrite_only_for_another_existing_file() {
    let (directory, mut app, _id) = app_with_pattern();
    seed_song_file(directory.path(), &app, "Other");
    let other_bytes = std::fs::read(song_path(directory.path(), "Other")).expect("other");

    let output = execute(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Mine".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("new target needs no flag");
    assert_eq!(app.filename, Some("Mine".to_owned()));
    assert!(!app.dirty);
    assert_eq!(output.summary().as_deref(), Some("Saved song as \"Mine\""));

    // Onto the other existing file without the flag: nothing changes.
    let before = app.song.clone();
    let error = execute(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Other".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("existing target needs overwrite");
    assert_eq!(error.code(), "confirmation_needed");
    assert_eq!(app.filename, Some("Mine".to_owned()));
    assert_eq!(app.song, before);
    assert_eq!(
        std::fs::read(song_path(directory.path(), "Other")).expect("other"),
        other_bytes
    );

    // With the flag the target is replaced and the binding follows.
    execute(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Other".to_owned(),
            flags: overwrite_flag(),
        },
    )
    .expect("overwrite flag permits replacement");
    assert_eq!(app.filename, Some("Other".to_owned()));
    assert_eq!(
        load_song(&song_path(directory.path(), "Other")).ok(),
        app.song
    );

    // Re-saving onto the bound name is a plain save, no flag required.
    execute(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Other".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("own binding needs no overwrite flag");
    assert_no_temp_files(directory.path());
}

#[test]
fn save_song_as_validates_the_new_name_before_touching_paths() {
    let (_directory, mut app, _id) = app_with_pattern();
    for bad in ["../evil", "a/b", r"a\b", "bad:name", ""] {
        let error = execute(
            &mut app,
            OperationRequest::SaveSongAs {
                name: bad.to_owned(),
                flags: overwrite_flag(),
            },
        )
        .expect_err("invalid target must refuse");
        assert_eq!(error.code(), "validation_failed", "{bad:?}");
    }
    assert_eq!(app.filename, None);
}
