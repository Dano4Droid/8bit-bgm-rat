//! Template file operations and template application (ticket 07):
//! create/rename/delete/save-from-song are atomic file operations gated
//! by the overwrite/confirm flags; applying a template is a document
//! mutation with one undo snapshot after the locked-chord and reference
//! validations.

use super::super::{AppOutput, ConfirmFlags, OperationOutput, OperationRequest, execute};
use super::overwrite_flag;
use crate::model::library::Library;
use crate::model::song::Pattern;
use crate::model::step::Step;
use crate::model::template::Template;
use crate::storage::{load_template, save_template, template_path};
use crate::ui::App;
use crate::ui::library::LOCKED_MESSAGE;
use crate::ui::test_support::{Call, CallLog, RecordingAudio};

fn app() -> (tempfile::TempDir, App, CallLog) {
    let directory = tempfile::tempdir().expect("temp dir");
    let (audio, log) = RecordingAudio::new();
    let mut app = App::new(Box::new(audio), directory.path());
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    log.borrow_mut().clear();
    (directory, app, log)
}

fn seed_template(directory: &std::path::Path, name: &str, library: Library) {
    save_template(&template_path(directory, name), &Template::new(library))
        .expect("seed template writes");
}

#[test]
fn list_templates_reads_the_directory_without_touching_app_state() {
    let (directory, mut app, _log) = app();
    seed_template(directory.path(), "Kit", app.builtin.as_ref().clone());
    std::fs::write(template_path(directory.path(), "Broken"), b"not a template")
        .expect("corrupt seed");
    app.templates = vec![crate::ui::configs::ConfigRow {
        name: "sentinel".to_owned(),
        counts: String::new(),
        modified: None,
    }];

    let output = execute(&mut app, OperationRequest::ListTemplates).expect("lists");

    let OperationOutput::App(AppOutput::TemplateList(rows)) = &output else {
        panic!("expected a template list, got {output:?}");
    };
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["Broken", "Kit"]);
    let kit = rows.iter().find(|row| row.name == "Kit").unwrap();
    assert!(kit.counts.contains('/'), "library counts: {}", kit.counts);
    let broken = rows.iter().find(|row| row.name == "Broken").unwrap();
    assert_eq!(broken.counts, "-", "an unreadable template counts as -");
    assert_eq!(output.summary(), None);
    // The read never replaces the UI-owned table (refresh owns that).
    assert_eq!(app.templates.len(), 1);
    assert_eq!(app.templates[0].name, "sentinel");
    assert!(!app.dirty);
    assert!(app.undo.is_empty());
}

#[test]
fn create_template_writes_the_builtin_snapshot_behind_the_overwrite_flag() {
    let (directory, mut app, _log) = app();
    let request = |flags| OperationRequest::CreateTemplate {
        name: "Kit".to_owned(),
        flags,
    };

    let output = execute(&mut app, request(ConfirmFlags::none())).expect("creates");
    assert_eq!(
        output,
        OperationOutput::App(AppOutput::TemplateSaved {
            name: "Kit".to_owned(),
            overwritten: false
        })
    );
    assert_eq!(output.summary().as_deref(), Some("Saved template \"Kit\""));
    let path = template_path(directory.path(), "Kit");
    let created = load_template(&path).expect("created template loads");
    assert_eq!(created.libraries, *app.builtin);
    let bytes_before = std::fs::read(&path).unwrap();

    let refused = execute(&mut app, request(ConfirmFlags::none())).expect_err("existing name");
    assert_eq!(refused.code(), "confirmation_needed");
    assert_eq!(refused.message(), "a template named Kit already exists");
    assert_eq!(
        std::fs::read(&path).unwrap(),
        bytes_before,
        "nothing changed"
    );

    let replaced = execute(&mut app, request(overwrite_flag())).expect("overwrite flag");
    assert_eq!(
        replaced,
        OperationOutput::App(AppOutput::TemplateSaved {
            name: "Kit".to_owned(),
            overwritten: true
        })
    );

    let bad = execute(
        &mut app,
        OperationRequest::CreateTemplate {
            name: "../evil".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("traversal");
    assert_eq!(bad.code(), "validation_failed");
    assert_eq!(bad.message(), "song name must not contain path separators");
}

#[test]
fn template_names_keep_the_existing_song_worded_validation_messages() {
    let (_directory, mut app, _log) = app();
    let refused = execute(
        &mut app,
        OperationRequest::CreateTemplate {
            name: "CON".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("reserved device name");
    assert_eq!(refused.code(), "validation_failed");
    assert_eq!(
        refused.message(),
        "song name \"CON\" is a reserved device name"
    );
}

#[test]
fn rename_template_moves_the_file_behind_the_overwrite_flag() {
    let (directory, mut app, _log) = app();
    seed_template(directory.path(), "One", app.builtin.as_ref().clone());
    seed_template(directory.path(), "Two", app.builtin.as_ref().clone());
    let one = template_path(directory.path(), "One");
    let two = template_path(directory.path(), "Two");

    let refused = execute(
        &mut app,
        OperationRequest::RenameTemplate {
            name: "One".to_owned(),
            new_name: "Two".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("existing target");
    assert_eq!(refused.code(), "confirmation_needed");
    assert!(one.exists() && two.exists(), "both files intact");

    let output = execute(
        &mut app,
        OperationRequest::RenameTemplate {
            name: "One".to_owned(),
            new_name: "Uno".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("renames");
    assert_eq!(
        output,
        OperationOutput::App(AppOutput::TemplateRenamed {
            previous_name: "One".to_owned(),
            name: "Uno".to_owned(),
            changed: true
        })
    );
    assert_eq!(
        output.summary().as_deref(),
        Some("Renamed template \"One\" to \"Uno\"")
    );
    assert!(!one.exists());
    assert!(template_path(directory.path(), "Uno").exists());

    let same = execute(
        &mut app,
        OperationRequest::RenameTemplate {
            name: "Uno".to_owned(),
            new_name: "Uno".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("same-name no-op");
    assert_eq!(
        same,
        OperationOutput::App(AppOutput::TemplateRenamed {
            previous_name: "Uno".to_owned(),
            name: "Uno".to_owned(),
            changed: false
        })
    );
    assert_eq!(same.summary(), None);

    let missing = execute(
        &mut app,
        OperationRequest::RenameTemplate {
            name: "Ghost".to_owned(),
            new_name: "New".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("missing source");
    assert_eq!(missing.code(), "not_found");

    // With the overwrite flag the target is replaced by the renamed file.
    let uno_bytes = std::fs::read(template_path(directory.path(), "Uno")).unwrap();
    execute(
        &mut app,
        OperationRequest::RenameTemplate {
            name: "Uno".to_owned(),
            new_name: "Two".to_owned(),
            flags: overwrite_flag(),
        },
    )
    .expect("overwrite rename");
    assert_eq!(std::fs::read(&two).unwrap(), uno_bytes);
    assert!(!template_path(directory.path(), "Uno").exists());
}

#[test]
fn delete_template_requires_the_confirm_flag() {
    let (directory, mut app, _log) = app();
    seed_template(directory.path(), "Kit", app.builtin.as_ref().clone());
    let path = template_path(directory.path(), "Kit");
    let request = |flags| OperationRequest::DeleteTemplate {
        name: "Kit".to_owned(),
        flags,
    };

    let refused = execute(&mut app, request(ConfirmFlags::none())).expect_err("unconfirmed");
    assert_eq!(refused.code(), "confirmation_needed");
    assert!(path.exists());

    let output = execute(&mut app, request(ConfirmFlags::confirmed())).expect("deletes");
    assert_eq!(
        output,
        OperationOutput::App(AppOutput::TemplateDeleted {
            name: "Kit".to_owned()
        })
    );
    assert_eq!(
        output.summary().as_deref(),
        Some("Deleted template \"Kit\"")
    );
    assert!(!path.exists());
    assert!(!app.dirty, "a template file op never touches the song");
    assert!(app.undo.is_empty());

    let missing = execute(&mut app, request(ConfirmFlags::confirmed())).expect_err("gone");
    assert_eq!(missing.code(), "not_found");
}

#[test]
fn save_template_from_song_writes_the_song_library_behind_the_overwrite_flag() {
    let (directory, mut app, _log) = app();
    seed_template(directory.path(), "Kit", app.builtin.as_ref().clone());
    app.song.as_mut().unwrap().libraries.tones[0].name = "song tone".to_owned();
    let path = template_path(directory.path(), "Kit");
    let before = std::fs::read(&path).unwrap();
    let request = |name: &str, flags| OperationRequest::SaveTemplateFromSong {
        name: name.to_owned(),
        flags,
    };

    let refused = execute(&mut app, request("Kit", ConfirmFlags::none())).expect_err("existing");
    assert_eq!(refused.code(), "confirmation_needed");
    assert_eq!(std::fs::read(&path).unwrap(), before);

    let output = execute(&mut app, request("Kit", overwrite_flag())).expect("saves over");
    assert_eq!(
        output,
        OperationOutput::App(AppOutput::TemplateSaved {
            name: "Kit".to_owned(),
            overwritten: true
        })
    );
    let saved = load_template(&path).expect("saved template loads");
    assert_eq!(saved.libraries.tones[0].name, "song tone");
    assert!(!app.dirty, "saving a template never dirties the song");
    assert!(app.undo.is_empty());

    let fresh = execute(&mut app, request("Fresh", ConfirmFlags::none())).expect("new name");
    assert_eq!(
        fresh,
        OperationOutput::App(AppOutput::TemplateSaved {
            name: "Fresh".to_owned(),
            overwritten: false
        })
    );

    app.song = None;
    let error = execute(&mut app, request("Fresh", overwrite_flag())).expect_err("no song");
    assert_eq!(error.code(), "not_found");
}

#[test]
fn save_template_from_song_refuses_an_invalid_library_without_touching_the_file() {
    let (directory, mut app, _log) = app();
    seed_template(directory.path(), "Kit", app.builtin.as_ref().clone());
    let path = template_path(directory.path(), "Kit");
    let before = std::fs::read(&path).unwrap();
    app.song.as_mut().unwrap().libraries.tones.clear();

    let error = execute(
        &mut app,
        OperationRequest::SaveTemplateFromSong {
            name: "Kit".to_owned(),
            flags: overwrite_flag(),
        },
    )
    .expect_err("zero-tone library");
    assert_eq!(error.code(), "io_error");
    assert!(error.message().contains("tones"), "{}", error.message());
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn apply_template_swaps_the_library_with_one_undo_step() {
    let (directory, mut app, log) = app();
    let mut library = app.builtin.as_ref().clone();
    library.tones[0].name = "templated".to_owned();
    seed_template(directory.path(), "Kit", library);
    let original = app.song.as_ref().unwrap().libraries.clone();
    assert_ne!(original.tones[0].name, "templated");
    log.borrow_mut().clear();

    let output = execute(
        &mut app,
        OperationRequest::ApplyTemplate {
            name: "Kit".to_owned(),
        },
    )
    .expect("applies");

    assert_eq!(
        output,
        OperationOutput::App(AppOutput::TemplateApplied {
            name: "Kit".to_owned()
        })
    );
    assert_eq!(
        output.summary().as_deref(),
        Some("Applied template \"Kit\"")
    );
    assert_eq!(
        app.song.as_ref().unwrap().libraries.tones[0].name,
        "templated"
    );
    assert!(app.dirty);
    assert_eq!(app.undo.len(), 1, "one undo step");
    assert!(
        log.borrow()
            .iter()
            .any(|call| matches!(call, Call::Library(_))),
        "the audio library refreshes: {:?}",
        log.borrow()
    );

    app.undo();
    assert_eq!(app.song.as_ref().unwrap().libraries, original);
}

#[test]
fn apply_template_refusals_leave_the_song_untouched() {
    let (directory, mut app, _log) = app();
    seed_template(directory.path(), "Kit", app.builtin.as_ref().clone());

    let missing = execute(
        &mut app,
        OperationRequest::ApplyTemplate {
            name: "Ghost".to_owned(),
        },
    )
    .expect_err("missing template");
    assert_eq!(missing.code(), "not_found");

    let bad_name = execute(
        &mut app,
        OperationRequest::ApplyTemplate {
            name: "a/b".to_owned(),
        },
    )
    .expect_err("bad name");
    assert_eq!(bad_name.code(), "validation_failed");

    // A tone the song references that the template lacks refuses by name.
    let mut custom = app.builtin.tones[0].clone();
    custom.id = 20;
    let song = app.song.as_mut().unwrap();
    song.libraries.tones.push(custom);
    song.generator.melo_tone = 20;
    let before = app.song.clone();
    let error = execute(
        &mut app,
        OperationRequest::ApplyTemplate {
            name: "Kit".to_owned(),
        },
    )
    .expect_err("missing tone");
    assert_eq!(error.code(), "validation_failed");
    assert!(
        error.message().contains("tone id 20"),
        "{}",
        error.message()
    );
    assert_eq!(app.song, before, "nothing changed");
    assert!(app.undo.is_empty(), "no snapshot on a refusal");
    assert!(!app.dirty);

    app.song = None;
    let no_song = execute(
        &mut app,
        OperationRequest::ApplyTemplate {
            name: "Kit".to_owned(),
        },
    )
    .expect_err("no song — template loads first, then the song check");
    // The template file exists, so the missing open song is the failure.
    assert_eq!(no_song.code(), "not_found");
}

#[test]
fn apply_template_refuses_progression_changes_while_patterns_exist() {
    let (directory, mut app, _log) = app();
    let mut library = app.builtin.as_ref().clone();
    library.chords[0].name = "Renamed".to_owned();
    seed_template(directory.path(), "Kit", library);
    let song = app.song.as_mut().unwrap();
    song.patterns.push(Pattern {
        id: 1,
        name: "Pattern 1".to_owned(),
        chord_spans: Vec::new(),
        layout: None,
        origin: None,
        steps: vec![Step::empty(); crate::model::song::PATTERN_STEPS],
    });
    let before = app.song.clone();

    let error = execute(
        &mut app,
        OperationRequest::ApplyTemplate {
            name: "Kit".to_owned(),
        },
    )
    .expect_err("locked chords");
    assert_eq!(error.code(), "forbidden");
    assert_eq!(error.message(), LOCKED_MESSAGE);
    assert_eq!(app.song, before);
    assert!(app.undo.is_empty());
    assert!(!app.dirty);
}

#[test]
fn rename_template_case_only_renames_never_need_overwrite_and_never_lose_the_file() {
    let (directory, mut app, _log) = app();
    seed_template(directory.path(), "Kit", app.builtin.as_ref().clone());
    seed_template(directory.path(), "Äthem", app.builtin.as_ref().clone());

    // ASCII case-only: the target is the source itself, so no flag.
    let output = execute(
        &mut app,
        OperationRequest::RenameTemplate {
            name: "Kit".to_owned(),
            new_name: "kit".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("ASCII case-only rename");
    assert_eq!(
        output,
        OperationOutput::App(AppOutput::TemplateRenamed {
            previous_name: "Kit".to_owned(),
            name: "kit".to_owned(),
            changed: true
        })
    );
    assert!(template_path(directory.path(), "kit").is_file());
    load_template(&template_path(directory.path(), "kit")).expect("the file survived");

    // Non-ASCII case-only takes the same path (canonical paths match).
    execute(
        &mut app,
        OperationRequest::RenameTemplate {
            name: "Äthem".to_owned(),
            new_name: "äthem".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("non-ASCII case-only rename");
    load_template(&template_path(directory.path(), "äthem")).expect("the file survived");

    // A same-name rename of a missing template is not_found, not a no-op.
    let missing = execute(
        &mut app,
        OperationRequest::RenameTemplate {
            name: "Ghost".to_owned(),
            new_name: "Ghost".to_owned(),
            flags: ConfirmFlags::none(),
        },
    )
    .expect_err("missing source");
    assert_eq!(missing.code(), "not_found");
}
