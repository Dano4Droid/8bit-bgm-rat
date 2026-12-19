//! SFX file lifecycle and unified snapshot history service-seam tests.

use super::SfxError;
use super::service::SfxService;
use super::storage::sfx_path;

fn workspace() -> tempfile::TempDir {
    tempfile::tempdir().expect("temp dir")
}

fn save_new(directory: &std::path::Path, name: &str, text: &str) -> SfxService {
    let mut service = SfxService::new(directory);
    service.set_voice_text(0, text.to_owned()).unwrap();
    service.save_as(name, true).unwrap();
    service
}

#[test]
fn rename_moves_saved_files_and_rebinds_only_the_active_binding() {
    let directory = workspace();
    save_new(directory.path(), "Other", "d4");
    let mut service = save_new(directory.path(), "One", "c4");
    assert!(!service.is_dirty());

    // Renaming another saved file leaves the active document and binding alone.
    let before = service.clone();
    service.rename("Other", "Moved", false).unwrap();
    assert!(!sfx_path(directory.path(), "Other").exists());
    assert!(sfx_path(directory.path(), "Moved").exists());
    assert_eq!(
        service, before,
        "inactive rename leaves active state unchanged"
    );

    // Renaming the active saved file moves it and rebinds the active name.
    service.rename("One", "Renamed", false).unwrap();
    assert!(!sfx_path(directory.path(), "One").exists());
    assert!(sfx_path(directory.path(), "Renamed").exists());
    assert_eq!(service.filename(), Some("Renamed"));
    assert_eq!(service.voice(0), Some("c4"));
    assert!(!service.is_dirty());
    assert_eq!(
        SfxService::open(directory.path(), "Renamed")
            .unwrap()
            .voice(0),
        Some("c4")
    );

    // A dirty active document keeps its dirty flag across rename; undo back
    // to the saved content still clears it because the binding follows.
    service.set_voice_text(0, "c4 d4".to_owned()).unwrap();
    assert!(service.is_dirty());
    service.rename("Renamed", "Renamed2", false).unwrap();
    assert_eq!(service.filename(), Some("Renamed2"));
    assert!(service.is_dirty());
    service.undo().unwrap();
    assert_eq!(service.voice(0), Some("c4"));
    assert!(
        !service.is_dirty(),
        "bound rename keeps the saved marker comparison working"
    );
}

#[test]
fn rename_requires_a_saved_binding_and_a_free_target_unless_overwrite() {
    let directory = workspace();
    save_new(directory.path(), "Source", "c4");
    save_new(directory.path(), "Target", "d4");
    let mut untitled = SfxService::new(directory.path());
    let error = untitled.rename_active("New", false).unwrap_err();
    assert!(
        error.message().contains("save first"),
        "untitled rename disabled: {error:?}"
    );

    let mut service = save_new(directory.path(), "Source2", "c4");
    service.rename("Source2", "Source2", false).unwrap();
    assert!(sfx_path(directory.path(), "Source2").exists());

    let error = service.rename("Source2", "Target", false).unwrap_err();
    assert!(
        matches!(error, SfxError::ConfirmationNeeded { .. }),
        "{error:?}"
    );
    assert!(sfx_path(directory.path(), "Source2").exists());
    assert_eq!(service.filename(), Some("Source2"));
    assert_eq!(
        SfxService::open(directory.path(), "Target")
            .unwrap()
            .voice(0),
        Some("d4")
    );

    service.rename("Source2", "Target", true).unwrap();
    assert!(!sfx_path(directory.path(), "Source2").exists());
    assert_eq!(service.filename(), Some("Target"));
    assert_eq!(
        SfxService::open(directory.path(), "Target")
            .unwrap()
            .voice(0),
        Some("c4")
    );

    let error = service.rename("Missing", "Fresh", false).unwrap_err();
    assert!(!error.message().is_empty());
    let error = service.rename("Target", "bad:name", false).unwrap_err();
    assert!(error.message().starts_with("sfx name"), "{error:?}");
    assert_eq!(service.filename(), Some("Target"));

    // Renaming another file onto the active binding is refused even with
    // overwrite, so the active saved content can never be replaced underneath
    // its live document and saved marker.
    save_new(directory.path(), "Third", "f4");
    let before = service.clone();
    let error = service.rename("Third", "Target", true).unwrap_err();
    assert!(matches!(error, SfxError::Conflict { .. }), "{error:?}");
    assert_eq!(service, before);
    assert!(sfx_path(directory.path(), "Third").exists());
    assert_eq!(
        SfxService::open(directory.path(), "Target")
            .unwrap()
            .voice(0),
        Some("c4")
    );
}

#[test]
fn inactive_rename_and_delete_leave_active_document_and_typing_group_untouched() {
    let directory = workspace();
    save_new(directory.path(), "Other", "d4");
    let mut service = SfxService::new(directory.path());
    service.edit_voice_text(0, "c".to_owned(), true).unwrap();
    let before = service.clone();
    service.rename("Other", "Moved", false).unwrap();
    assert_eq!(
        service, before,
        "inactive rename leaves typing/history alone"
    );
    service.delete("Moved", true).unwrap();
    assert_eq!(
        service, before,
        "inactive delete leaves typing/history alone"
    );
    // The still-open typing group coalesces the next plain character.
    service.edit_voice_text(0, "cd".to_owned(), true).unwrap();
    service.undo().unwrap();
    assert_eq!(service.voice(0), Some(""));
}

#[test]
fn delete_requires_confirmation_and_clears_active_binding_and_marker_dirty() {
    let directory = workspace();
    save_new(directory.path(), "Other", "d4");
    let mut service = save_new(directory.path(), "Active", "t120 c4");
    assert!(!service.is_dirty());

    let error = service.delete("Active", false).unwrap_err();
    assert!(
        matches!(error, SfxError::ConfirmationNeeded { .. }),
        "{error:?}"
    );
    assert!(sfx_path(directory.path(), "Active").exists());
    assert_eq!(service.filename(), Some("Active"));

    let error = service.delete("Missing", true).unwrap_err();
    assert!(!error.message().is_empty());

    let before = service.clone();
    service.delete("Other", true).unwrap();
    assert!(!sfx_path(directory.path(), "Other").exists());
    assert_eq!(service, before, "inactive delete leaves active state alone");

    // Deleting the active saved file keeps the editor content and history as
    // an untitled dirty SFX whose dirty flag undo/redo can never clear.
    service.delete("Active", true).unwrap();
    assert!(!sfx_path(directory.path(), "Active").exists());
    assert_eq!(service.filename(), None);
    assert_eq!(service.voice(0), Some("t120 c4"));
    assert!(service.is_dirty());
    service.set_voice_text(0, "t120 c4 d4".to_owned()).unwrap();
    service.undo().unwrap();
    assert_eq!(service.voice(0), Some("t120 c4"));
    assert!(
        service.is_dirty(),
        "untitled content after deleting the active file stays dirty"
    );
    service.save_as("ActiveAgain", false).unwrap();
    assert_eq!(service.filename(), Some("ActiveAgain"));
    assert!(!service.is_dirty());
}

#[test]
fn save_as_preserves_history_records_the_new_marker_and_clears_dirty_on_matching_undo() {
    let directory = workspace();
    let mut service = SfxService::new(directory.path());
    service.set_voice_text(0, "c4".to_owned()).unwrap();
    service.save_as("First", true).unwrap();
    assert!(!service.is_dirty());

    service.set_voice_text(0, "c4 d4".to_owned()).unwrap();
    assert!(service.is_dirty());
    service.save_as("Second", false).unwrap();
    assert_eq!(service.filename(), Some("Second"));
    assert!(!service.is_dirty());
    assert!(
        SfxService::open(directory.path(), "First")
            .unwrap()
            .voices()
            .eq(&["c4".to_owned()]),
        "save as leaves the previous file untouched"
    );

    // History survived Save As: undo goes back to the previous content, which
    // no longer matches the Second saved snapshot.
    service.undo().unwrap();
    assert_eq!(service.voice(0), Some("c4"));
    assert!(service.is_dirty());
    service.redo().unwrap();
    assert_eq!(service.voice(0), Some("c4 d4"));
    assert!(
        !service.is_dirty(),
        "redo to the saved snapshot clears dirty"
    );

    // Save keeps history too and moves the saved snapshot marker.
    service.undo().unwrap();
    service.set_voice_text(0, "e4".to_owned()).unwrap();
    service.save().unwrap();
    assert!(!service.is_dirty());
    service.undo().unwrap();
    assert_eq!(service.voice(0), Some("c4"));
    assert!(service.is_dirty());
    service.redo().unwrap();
    assert_eq!(service.voice(0), Some("e4"));
    assert!(!service.is_dirty());

    // A failed Save As leaves binding, dirty, history and saved marker intact.
    service.set_voice_text(0, "e4 zzz".to_owned()).unwrap();
    let before = service.clone();
    let error = service.save_as("Broken", false).unwrap_err();
    assert!(error.message().contains("MML:"), "{error:?}");
    assert_eq!(service, before);
    let error = service.save_as("bad:name", false).unwrap_err();
    assert!(error.message().starts_with("sfx name"), "{error:?}");
    assert_eq!(service, before);
}

#[test]
fn untitled_edits_stay_dirty_after_undo_and_new_open_reset_history() {
    let directory = workspace();
    let mut service = SfxService::new(directory.path());
    assert!(!service.is_dirty());
    service.set_voice_text(0, "c4".to_owned()).unwrap();
    assert!(service.is_dirty());
    service.undo().unwrap();
    assert_eq!(service.voice(0), Some(""));
    assert!(
        service.is_dirty(),
        "untitled undo never clears the dirty flag"
    );
    service.redo().unwrap();
    assert_eq!(service.voice(0), Some("c4"));

    // A new edit clears redo.
    service.set_voice_text(0, "d4".to_owned()).unwrap();
    let error = service.redo().unwrap_err();
    assert!(error.message().contains("redo"), "{error:?}");

    service.save_as("Saved", true).unwrap();
    service.set_voice_text(0, "d4 e4".to_owned()).unwrap();
    service.open_into("Saved").unwrap();
    assert_eq!(service.voice(0), Some("d4"));
    assert!(!service.is_dirty());
    let error = service.undo().unwrap_err();
    assert!(error.message().contains("undo"), "{error:?}");
    let error = service.redo().unwrap_err();
    assert!(error.message().contains("redo"), "{error:?}");

    service.set_voice_text(0, "d4 e4".to_owned()).unwrap();
    service.new_document();
    assert_eq!(service.voice(0), Some(""));
    assert_eq!(service.filename(), None);
    assert!(!service.is_dirty());
    assert!(service.undo().is_err());
}

#[test]
fn typing_runs_coalesce_while_boundaries_and_voice_ops_are_separate_steps() {
    let directory = workspace();
    let mut service = SfxService::new(directory.path());
    service.edit_voice_text(0, "t".to_owned(), true).unwrap();
    service.edit_voice_text(0, "t1".to_owned(), true).unwrap();
    service.edit_voice_text(0, "t12".to_owned(), true).unwrap();
    service.undo().unwrap();
    assert_eq!(service.voice(0), Some(""), "typing run coalesced");
    service.redo().unwrap();
    assert_eq!(service.voice(0), Some("t12"));

    // Paste/newline boundaries are separate steps.
    service
        .edit_voice_text(0, "t12 c4".to_owned(), false)
        .unwrap();
    service.undo().unwrap();
    assert_eq!(service.voice(0), Some("t12"));
    service.undo().unwrap();
    assert_eq!(service.voice(0), Some(""));
    service.redo().unwrap();
    service.redo().unwrap();
    service
        .edit_voice_text(0, "t12 c4\n".to_owned(), false)
        .unwrap();
    service.undo().unwrap();
    assert_eq!(service.voice(0), Some("t12 c4"));

    // Closing a typing group starts a new coalesced step.
    service
        .edit_voice_text(0, "t12 c4d".to_owned(), true)
        .unwrap();
    service.close_typing_group();
    service
        .edit_voice_text(0, "t12 c4de".to_owned(), true)
        .unwrap();
    service.undo().unwrap();
    assert_eq!(service.voice(0), Some("t12 c4d"));

    // Voice add/remove are structural single steps and close typing groups.
    let mut service = SfxService::new(directory.path());
    service.edit_voice_text(0, "c4".to_owned(), true).unwrap();
    service.add_voice().unwrap();
    service.edit_voice_text(1, "d4".to_owned(), true).unwrap();
    service.undo().unwrap();
    assert_eq!(service.voice(1), Some(""));
    service.undo().unwrap();
    assert_eq!(service.voice_count(), 1);
    assert_eq!(service.voice(0), Some("c4"));
    service.undo().unwrap();
    assert_eq!(service.voice(0), Some(""));
    service.redo().unwrap();
    service.redo().unwrap();
    assert_eq!(service.voice_count(), 2);
    service.remove_voice(0).unwrap();
    service.undo().unwrap();
    assert_eq!(service.voice_count(), 2);
    assert_eq!(service.voice(0), Some("c4"));
}
