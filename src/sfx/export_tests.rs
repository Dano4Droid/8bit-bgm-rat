//! SFX MML asset export tests at the service seam.

use std::fs;
use std::path::Path;

use super::service::SfxService;
use super::{SfxError, validate_voice};

fn workspace() -> tempfile::TempDir {
    tempfile::tempdir().expect("temp dir")
}

fn export_folder(root: &Path, name: &str) -> std::path::PathBuf {
    root.join("export").join("sfx").join(name)
}

fn with_voices(root: &Path, name: Option<&str>, voices: &[&str]) -> SfxService {
    let mut service = SfxService::new(root);
    for (index, text) in voices.iter().enumerate() {
        if index >= service.voice_count() {
            service.add_voice().expect("voice room");
        }
        service
            .set_voice_text(index, (*text).to_owned())
            .expect("voice text");
    }
    if let Some(name) = name {
        service.save_as(name, true).expect("saved sfx");
    }
    service
}

#[test]
fn export_validates_every_voice_before_note_checks_name_or_writes() {
    let directory = workspace();
    let mut service = SfxService::new(directory.path());
    service.set_voice_text(0, "r4".into()).unwrap();
    service.add_voice().unwrap();
    service.set_voice_text(1, "c4 zzz".into()).unwrap();

    let error = service.export().unwrap_err();
    assert!(
        matches!(error, SfxError::Validation { voice: 2, .. }),
        "{error:?}"
    );
    assert_eq!(
        error.message(),
        format!("voice 2: {}", validate_voice("c4 zzz").unwrap_err())
    );
    assert!(!directory.path().join("export").exists());

    // A bound but invalid draft also refuses before touching the export folder.
    let directory = workspace();
    let mut service = with_voices(directory.path(), Some("Sting"), &["c4"]);
    service.set_voice_text(0, "c4 zzz".into()).unwrap();
    let error = service.export().unwrap_err();
    assert!(
        matches!(error, SfxError::Validation { voice: 1, .. }),
        "{error:?}"
    );
    assert!(!directory.path().join("export").exists());
}

#[test]
fn export_refuses_note_less_documents_before_requiring_a_name_and_writes_nothing() {
    for voices in [
        &[][..],
        &["r4"][..],
        &["V50 @2"][..],
        &["r4", "V50"][..],
        &["", "  \n"][..],
    ] {
        let directory = workspace();
        let service = with_voices(directory.path(), None, voices);
        let error = service.export().unwrap_err();
        assert_eq!(error.message(), "nothing to export", "{voices:?}");
        assert!(!directory.path().join("export").exists(), "{voices:?}");
    }

    let directory = workspace();
    let service = with_voices(directory.path(), Some("Silent"), &["r4", "V50"]);
    let error = service.export().unwrap_err();
    assert_eq!(error.message(), "nothing to export");
    assert!(!directory.path().join("export").exists());
}

#[test]
fn export_requires_a_bound_name_after_validation_and_note_checks() {
    let directory = workspace();
    let service = with_voices(directory.path(), None, &["c4"]);
    let error = service.export().unwrap_err();
    assert!(matches!(error, SfxError::InvalidName { .. }), "{error:?}");
    assert!(error.message().contains("Save As"), "{error:?}");
    assert!(!directory.path().join("export").exists());
}

#[test]
fn export_writes_non_empty_voices_with_zero_based_indices_and_skips_empty_voices() {
    let directory = workspace();
    let service = with_voices(
        directory.path(),
        Some("Sting"),
        &["t120 c4 d4", "  \n", "r4", "V50 @2\n"],
    );
    let music = directory.path().join("export").join("music.json");
    fs::create_dir_all(music.parent().unwrap()).unwrap();
    fs::write(&music, b"{\"music\":true}\n").unwrap();

    let export = service.export().expect("exports");
    assert_eq!(
        export.paths,
        vec![
            "export/sfx/Sting/voice-0.mml".to_owned(),
            "export/sfx/Sting/voice-2.mml".to_owned(),
            "export/sfx/Sting/voice-3.mml".to_owned(),
        ]
    );
    let folder = export_folder(directory.path(), "Sting");
    assert_eq!(fs::read(folder.join("voice-0.mml")).unwrap(), b"t120 c4 d4");
    assert!(!folder.join("voice-1.mml").exists(), "empty voice skipped");
    assert_eq!(fs::read(folder.join("voice-2.mml")).unwrap(), b"r4");
    assert_eq!(fs::read(folder.join("voice-3.mml")).unwrap(), b"V50 @2\n");
    assert!(!folder.join("voice-0.mml.tmp").exists(), "no temp left");
    assert_eq!(
        fs::read(&music).unwrap(),
        b"{\"music\":true}\n",
        "music export untouched"
    );
}

#[test]
fn export_removes_stale_voice_files_and_leaves_unrelated_files_alone() {
    let directory = workspace();
    let mut service = with_voices(directory.path(), Some("Sting"), &["c4", "d4", "e4", "f4"]);
    service.export().expect("first export");
    let folder = export_folder(directory.path(), "Sting");
    fs::write(folder.join("voice-7.mml"), b"stale").unwrap();
    fs::write(folder.join("notes.txt"), b"keep").unwrap();
    fs::write(folder.join("voice-x.mml"), b"keep too").unwrap();
    fs::create_dir(folder.join("voice-8.mml")).unwrap();
    let other = export_folder(directory.path(), "Other");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("voice-0.mml"), b"other").unwrap();

    // Two voices become empty; the remaining non-empty voices keep their
    // original zero-based indices.
    service.set_voice_text(1, String::new()).unwrap();
    service.set_voice_text(3, " ".into()).unwrap();
    let export = service.export().expect("second export");
    assert_eq!(
        export.paths,
        vec![
            "export/sfx/Sting/voice-0.mml".to_owned(),
            "export/sfx/Sting/voice-2.mml".to_owned(),
        ]
    );
    assert!(!folder.join("voice-1.mml").exists());
    assert!(!folder.join("voice-3.mml").exists());
    assert!(!folder.join("voice-7.mml").exists());
    assert!(folder.join("voice-8.mml").is_dir(), "directories untouched");
    assert_eq!(fs::read(folder.join("notes.txt")).unwrap(), b"keep");
    assert_eq!(fs::read(folder.join("voice-x.mml")).unwrap(), b"keep too");
    assert_eq!(fs::read(other.join("voice-0.mml")).unwrap(), b"other");
    assert_eq!(fs::read(folder.join("voice-0.mml")).unwrap(), b"c4");
    assert_eq!(fs::read(folder.join("voice-2.mml")).unwrap(), b"e4");
}

#[test]
fn export_write_failure_is_atomic_and_skips_stale_cleanup() {
    let directory = workspace();
    let mut service = with_voices(directory.path(), Some("Sting"), &["c4", "d4"]);
    service.export().expect("first export");
    let folder = export_folder(directory.path(), "Sting");
    let previous0 = fs::read(folder.join("voice-0.mml")).unwrap();
    let previous1 = fs::read(folder.join("voice-1.mml")).unwrap();
    fs::write(folder.join("voice-7.mml"), b"stale").unwrap();
    fs::create_dir(folder.join("voice-0.mml.tmp")).unwrap();

    service.set_voice_text(0, "e4".into()).unwrap();
    let error = service.export().unwrap_err();
    assert!(error.message().contains("exporting"), "{error:?}");
    assert_eq!(fs::read(folder.join("voice-0.mml")).unwrap(), previous0);
    assert_eq!(fs::read(folder.join("voice-1.mml")).unwrap(), previous1);
    assert!(
        folder.join("voice-7.mml").exists(),
        "stale files stay when writes fail"
    );
}
