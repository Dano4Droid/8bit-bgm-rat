//! Operation-seam tests: classification, validation, confirm flags, structured
//! codes and the read family. Mutation semantics live in [`mutations`], song
//! file semantics in [`file_ops`] and [`rename_delete`].

mod app_family;
mod arrangement_edits;
mod batch;
mod batch_isolation;
mod batch_support;
mod batch_sync;
mod chord_mask_tests;
mod chord_progression_create;
mod duration_reads;
mod file_ops;
mod generate_stored_block_tests;
mod generation_warnings_tests;
mod generator_tests;
mod generator_update_tests;
mod generator_validation_reuse;
mod library_generator;
mod mutations;
mod regenerate_commit_tests;
mod regenerate_freeze_resolution_tests;
mod regenerate_freeze_tests;
mod regenerate_lane_stats_tests;
mod regenerate_override_validation_tests;
mod regenerate_overrides_tests;
mod regenerate_preview_equality_tests;
mod regenerate_preview_tests;
mod regenerate_slot_failure_tests;
mod regenerate_slot_lifecycle_tests;
mod regenerate_slot_tests;
mod rename_delete;
mod song_analysis;
mod song_edits;
mod span_edits;
mod step_edits;
mod template_family;
mod timing_edits;
mod undo_redo_tests;

use super::{
    AppOutput, ConfirmFlags, ConfirmationKind, OperationClass, OperationError, OperationOutput,
    OperationRequest, execute, require_confirmation, validate_file_name, validate_pattern_name,
};
use crate::model::ids::PatternId;
use crate::model::song::Song;
use crate::ui::App;
use crate::ui::files::{FileKind, FileRow};
use crate::ui::test_support::RecordingAudio;

fn app_with_pattern() -> (tempfile::TempDir, App, PatternId) {
    let directory = tempfile::tempdir().expect("temp dir");
    let (audio, _log) = RecordingAudio::new();
    let mut app = App::new(Box::new(audio), directory.path());
    app.new_empty_pattern();
    let id = app
        .song
        .as_ref()
        .and_then(|song| song.patterns.first())
        .expect("one pattern")
        .id;
    // Clean baseline: ignore the setup edit's own snapshot and dirty flag.
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    (directory, app, id)
}

/// The `discard` confirm flag, as a confirmed UI dialog or API caller sets it.
pub(crate) fn discard_flag() -> ConfirmFlags {
    ConfirmFlags {
        discard: true,
        overwrite: false,
        confirm: false,
    }
}

/// The `overwrite` confirm flag.
pub(crate) fn overwrite_flag() -> ConfirmFlags {
    ConfirmFlags {
        discard: false,
        overwrite: true,
        confirm: false,
    }
}

/// Seed a saved song file directly through storage, bypassing the app, so a
/// test can also seed names the app's own creation validation would refuse
/// (a historically accepted dotted stem).
pub(crate) fn seed_song_file(directory: &std::path::Path, app: &App, name: &str) {
    let song = app.song.as_ref().expect("open song").clone();
    crate::storage::save_song(&crate::storage::song_path(directory, name), &song)
        .expect("seed writes");
}

/// Fail if any atomic-write temp file was left behind in `directory`.
pub(crate) fn assert_no_temp_files(directory: &std::path::Path) {
    for entry in std::fs::read_dir(directory).expect("dir") {
        let name = entry.expect("entry").file_name();
        assert!(
            !name.to_string_lossy().ends_with(".tmp"),
            "leftover temp file {name:?}"
        );
    }
}

fn pattern_name(app: &App, id: PatternId) -> String {
    app.song
        .as_ref()
        .and_then(|song| song.pattern(id))
        .expect("pattern exists")
        .name
        .clone()
}

#[test]
fn requests_carry_their_classification_and_operation_name() {
    let cases = [
        (
            OperationRequest::ListSongs,
            OperationClass::Read,
            "list_songs",
        ),
        (
            OperationRequest::RenamePattern {
                pattern_id: 1,
                name: "Lead".to_owned(),
            },
            OperationClass::DocumentMutation,
            "rename_pattern",
        ),
        (
            OperationRequest::DeletePattern {
                pattern_id: 1,
                flags: ConfirmFlags::none(),
            },
            OperationClass::DocumentMutation,
            "delete_pattern",
        ),
        (
            OperationRequest::SetSongMetadata {
                title: None,
                author: None,
                notes: None,
            },
            OperationClass::DocumentMutation,
            "set_song_metadata",
        ),
        (
            OperationRequest::NewPattern { name: None },
            OperationClass::DocumentMutation,
            "new_pattern",
        ),
        (
            OperationRequest::InsertArrangementReference {
                pattern_id: 1,
                slot: 0,
            },
            OperationClass::DocumentMutation,
            "insert_arrangement_reference",
        ),
        (
            OperationRequest::SetPlayRange {
                play_start: None,
                play_end: None,
            },
            OperationClass::DocumentMutation,
            "set_play_range",
        ),
        (
            OperationRequest::ResetPlayRange,
            OperationClass::DocumentMutation,
            "reset_play_range",
        ),
        (
            OperationRequest::CycleSongBpm { delta: 1 },
            OperationClass::DocumentMutation,
            "cycle_song_bpm",
        ),
        (
            OperationRequest::GetSongDuration,
            OperationClass::Read,
            "get_song_duration",
        ),
        (
            OperationRequest::AnalyzeSong,
            OperationClass::Read,
            "analyze_song",
        ),
        (
            OperationRequest::GetSongGenerator,
            OperationClass::Read,
            "get_song_generator",
        ),
    ];
    for (request, class, name) in cases {
        assert_eq!(request.classification(), class, "{name}");
        assert_eq!(request.name(), name);
    }
}

#[test]
fn file_names_reject_separators_traversal_and_absurd_names() {
    // Ticket 04 generalized the ticket-02 charset validator: names the
    // free-text Save As prompt has always accepted (dots, non-ASCII,
    // over-64 stems) stay valid; only unsafe names refuse.
    let sixty_five = "a".repeat(65);
    for valid in [
        "Demo",
        "My Song-1_x",
        "a",
        "a..b",
        "song.bgmrat",
        "café",
        "Song (1)",
        sixty_five.as_str(),
    ] {
        assert!(validate_file_name(valid).is_ok(), "{valid:?} must pass");
    }
    let absurd = "a".repeat(300);
    for invalid in [
        "",
        "   ",
        "../evil",
        "..",
        ".",
        "a/b",
        r"a\b",
        " leading",
        "trailing ",
        "trailingdot.",
        "bad:name",
        "bad*name",
        "tab\tname",
        "CON",
        "con.txt",
        absurd.as_str(),
    ] {
        let error = validate_file_name(invalid).expect_err("must reject");
        assert_eq!(error.code(), "validation_failed", "{invalid:?}");
    }
}

#[test]
fn file_name_validation_keeps_exact_song_wording_for_every_rule() {
    let long = "a".repeat(249);
    let cases = [
        ("", "song name must not be empty"),
        ("   ", "song name must not be empty"),
        (
            " leading",
            "song name must not have leading or trailing whitespace",
        ),
        (
            "trailing ",
            "song name must not have leading or trailing whitespace",
        ),
        ("..", "song name must not be a traversal component"),
        (".", "song name must not be a traversal component"),
        ("a/b", "song name must not contain path separators"),
        (r"a\b", "song name must not contain path separators"),
        ("trailingdot.", "song name must not end with a dot"),
        (long.as_str(), "song name exceeds 248 characters"),
        (
            "bad:name",
            "song name contains characters that are invalid in a file name",
        ),
        (
            "bad*name",
            "song name contains characters that are invalid in a file name",
        ),
        (
            "tab\tname",
            "song name contains characters that are invalid in a file name",
        ),
        ("CON", "song name \"CON\" is a reserved device name"),
        ("con.txt", "song name \"con.txt\" is a reserved device name"),
    ];
    for (name, message) in cases {
        let error = validate_file_name(name).expect_err("must reject");
        assert_eq!(error.message(), message, "{name:?}");
    }
}

#[test]
fn pattern_names_reject_empty_overlong_and_non_printable_names() {
    for valid in ["Lead", "My Pattern *1", "a"] {
        assert!(validate_pattern_name(valid).is_ok(), "{valid:?} must pass");
    }
    let sixty_five = "a".repeat(65);
    for invalid in ["", "   ", "tab\tname", sixty_five.as_str()] {
        let error = validate_pattern_name(invalid).expect_err("must reject");
        assert_eq!(error.code(), "validation_failed", "{invalid:?}");
    }
}

#[test]
fn missing_confirm_flags_return_structured_confirmation_needed() {
    let cases = [
        (ConfirmationKind::Discard, "discard"),
        (ConfirmationKind::Overwrite, "overwrite"),
        (ConfirmationKind::Confirm, "confirm"),
    ];
    for (kind, flag) in cases {
        let error =
            require_confirmation(kind, &ConfirmFlags::none(), "need it").expect_err("flag absent");
        assert_eq!(error.code(), "confirmation_needed", "{flag}");
        assert!(error.to_string().contains("need it"), "{flag}");
    }
    assert!(
        require_confirmation(
            ConfirmationKind::Discard,
            &ConfirmFlags {
                discard: true,
                overwrite: false,
                confirm: false
            },
            "need it"
        )
        .is_ok()
    );
    assert!(
        require_confirmation(
            ConfirmationKind::Overwrite,
            &ConfirmFlags {
                discard: false,
                overwrite: true,
                confirm: false
            },
            "need it"
        )
        .is_ok()
    );
    assert!(
        require_confirmation(
            ConfirmationKind::Confirm,
            &ConfirmFlags::confirmed(),
            "need it"
        )
        .is_ok()
    );
}

#[test]
fn error_codes_match_the_api_envelope_vocabulary() {
    assert_eq!(
        OperationError::ConfirmationNeeded {
            message: "m".into()
        }
        .code(),
        "confirmation_needed"
    );
    assert_eq!(
        OperationError::NotFound {
            resource: "song".into()
        }
        .code(),
        "not_found"
    );
    assert_eq!(
        OperationError::ValidationFailed {
            message: "m".into()
        }
        .code(),
        "validation_failed"
    );
    assert_eq!(
        OperationError::Forbidden {
            message: "m".into()
        }
        .code(),
        "forbidden"
    );
    assert_eq!(
        OperationError::Io {
            message: "m".into()
        }
        .code(),
        "io_error"
    );
}

#[test]
fn list_songs_reads_the_directory_without_touching_app_state() {
    let (_directory, mut app, _id) = app_with_pattern();
    assert!(app.save_to("Beta", None));
    assert!(app.save_to("alpha", None));
    app.files = vec![FileRow {
        kind: FileKind::Song,
        name: "sentinel".to_owned(),
        title: String::new(),
        bpm: None,
        bars: 0,
        patterns: 0,
        modified: None,
    }];
    app.dirty = true;
    let undo_before = app.undo.len();

    let output = execute(&mut app, OperationRequest::ListSongs).expect("list succeeds");

    let OperationOutput::SongList(rows) = output else {
        panic!("expected a song list");
    };
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["alpha", "Beta"]);
    assert!(rows.iter().all(|row| row.patterns == 1));
    // A read is side-effect free: the UI-owned list, dirty flag and undo stack stay put.
    assert_eq!(app.files.len(), 1);
    assert_eq!(app.files[0].name, "sentinel");
    assert!(app.dirty);
    assert_eq!(app.undo.len(), undo_before);
}

fn song_document(output: OperationOutput) -> (Option<String>, bool, Song) {
    let OperationOutput::App(AppOutput::SongDocument {
        filename,
        dirty,
        document,
    }) = output
    else {
        panic!("expected the song document");
    };
    (filename, dirty, document)
}

#[test]
fn get_song_returns_the_live_document_without_side_effects() {
    let (_directory, mut app, id) = app_with_pattern();
    let live = app.song.clone().expect("open song");

    let output = execute(&mut app, OperationRequest::GetSong).expect("song read");
    assert_eq!(output.summary(), None);
    let (filename, dirty, document) = song_document(output);
    assert_eq!(filename, None, "an untitled song has no filename");
    assert!(!dirty);
    assert_eq!(document, live);
    assert_eq!(document.patterns[0].id, id);
    assert!(!app.dirty && app.undo.is_empty() && app.redo.is_empty());

    // A mutation is reflected on the next read, and the read itself still
    // takes no snapshot and carries no summary.
    execute(
        &mut app,
        OperationRequest::RenamePattern {
            pattern_id: id,
            name: "Lead".to_owned(),
        },
    )
    .expect("rename");
    assert!(app.dirty);
    let undo_before = app.undo.len();
    let output = execute(&mut app, OperationRequest::GetSong).expect("song read after rename");
    assert_eq!(output.summary(), None);
    let (filename, dirty, document) = song_document(output);
    assert_eq!(filename, None);
    assert!(dirty);
    assert_eq!(document.patterns[0].name, "Lead");
    assert_eq!(document, app.song.clone().expect("open song"));
    assert_eq!(app.undo.len(), undo_before, "the read took no snapshot");

    // Once bound to a file, the read reports the binding and saved state.
    assert!(app.save_to("anthem", None));
    let undo_before = app.undo.len();
    let output = execute(&mut app, OperationRequest::GetSong).expect("song read after save");
    let (filename, dirty, document) = song_document(output);
    assert_eq!(filename.as_deref(), Some("anthem"));
    assert!(!dirty);
    assert_eq!(document, app.song.clone().expect("open song"));
    assert_eq!(app.undo.len(), undo_before);
}
