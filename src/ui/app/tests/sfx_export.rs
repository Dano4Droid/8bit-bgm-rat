//! SFX MML export action, validation order, name prompt and status at the App seam.

use std::fs;
use std::path::Path;

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{paste, press, press_with, select_file_row, type_text};
use crate::sfx::{SfxService, validate_voice};
use crate::ui::dialog::Dialog;
use crate::ui::files::FileKind;
use crate::ui::screen::Tab;
use crate::ui::sfx::SfxFocus;

fn enter_sfx(app: &mut crate::ui::App) {
    super::enter_sfx(app);
}

fn ctrl_e(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('e'), KeyModifiers::CONTROL);
}

fn save_sfx(directory: &Path, name: &str, voices: &[&str]) {
    let mut service = SfxService::new(directory);
    for (index, text) in voices.iter().enumerate() {
        if index >= service.voice_count() {
            service.add_voice().unwrap();
        }
        service.set_voice_text(index, (*text).to_owned()).unwrap();
    }
    service.save_as(name, true).unwrap();
}

fn export_folder(directory: &Path, name: &str) -> std::path::PathBuf {
    directory.join("export").join("sfx").join(name)
}

#[test]
fn ctrl_e_validates_refuses_silent_documents_then_prompts_untitled_name() {
    let (directory, mut app, _log) = super::app();
    enter_sfx(&mut app);

    // Empty untitled: no note, no prompt, no files.
    ctrl_e(&mut app);
    assert!(app.dialog.is_none());
    assert_eq!(app.status_message(), Some("nothing to export"));
    assert!(!directory.path().join("export").exists());

    // Rest-only untitled refuses before prompting for a name.
    paste(&mut app, "r4");
    ctrl_e(&mut app);
    assert!(app.dialog.is_none());
    assert_eq!(app.status_message(), Some("nothing to export"));
    assert!(!directory.path().join("export").exists());

    // State-only untitled also refuses before prompting for a name.
    let (state_dir, mut state_app, _log) = super::app();
    enter_sfx(&mut state_app);
    paste(&mut state_app, "V50 @2");
    ctrl_e(&mut state_app);
    assert!(state_app.dialog.is_none());
    assert_eq!(state_app.status_message(), Some("nothing to export"));
    assert!(!state_dir.path().join("export").exists());

    // Invalid MML surfaces Pyxel's error first, even when note-less/untitled.
    let (bad_dir, mut bad_app, _log) = super::app();
    enter_sfx(&mut bad_app);
    paste(&mut bad_app, "r4 zzz");
    let expected = validate_voice("r4 zzz").unwrap_err();
    ctrl_e(&mut bad_app);
    assert!(bad_app.dialog.is_none());
    let status = bad_app.status_message().expect("validation error");
    assert!(status.contains(&expected), "{status:?} vs {expected:?}");
    assert!(status.contains("voice 1:"), "{status}");
    assert!(!bad_dir.path().join("export").exists());

    // Valid untitled note prompts Save SFX as; Cancel writes nothing.
    let (directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "t120 c4");
    ctrl_e(&mut app);
    match app.dialog.as_ref().expect("save name prompt") {
        Dialog::Text { title, field, .. } => {
            assert_eq!(title, "Save SFX as");
            assert_eq!(field.value(), "");
        }
        other => panic!("expected Save As prompt, got {other:?}"),
    }
    press(&mut app, KeyCode::Esc);
    assert!(app.dialog.is_none());
    assert!(!directory.path().join("export").exists());
    assert!(!directory.path().join("sfx").exists());

    // Invalid name failure keeps the prompt open and writes nothing.
    ctrl_e(&mut app);
    type_text(&mut app, "bad:name");
    assert!(matches!(
        app.dialog,
        Some(Dialog::Text { error: Some(_), .. })
    ));
    assert!(!directory.path().join("export").exists());
    assert!(!directory.path().join("sfx").exists());
    press(&mut app, KeyCode::Esc);
    assert!(app.dialog.is_none());

    // Saving under a valid name continues straight to export and reports paths.
    ctrl_e(&mut app);
    type_text(&mut app, "Sting");
    assert!(app.dialog.is_none());
    assert!(!app.sfx_dirty());
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Sting"));
    assert_eq!(
        app.status_message(),
        Some("Exported export/sfx/Sting/voice-0.mml")
    );
    assert_eq!(
        fs::read(export_folder(directory.path(), "Sting").join("voice-0.mml")).unwrap(),
        b"t120 c4"
    );
    assert_eq!(
        SfxService::open(directory.path(), "Sting")
            .unwrap()
            .voice(0),
        Some("t120 c4")
    );
}

#[test]
fn ctrl_e_untitled_overwrite_cancel_writes_no_export_or_overwrite() {
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Taken", &["d4"]);
    enter_sfx(&mut app);
    paste(&mut app, "c4");
    ctrl_e(&mut app);
    type_text(&mut app, "Taken");
    assert!(matches!(app.dialog, Some(Dialog::Confirm { .. })));
    press(&mut app, KeyCode::Enter); // Cancel is the default
    assert!(app.dialog.is_none());
    assert_eq!(app.sfx.as_ref().unwrap().filename(), None);
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4"));
    assert_eq!(
        SfxService::open(directory.path(), "Taken")
            .unwrap()
            .voice(0),
        Some("d4"),
        "existing saved SFX untouched"
    );
    assert!(!directory.path().join("export").exists());
}

#[test]
fn ctrl_e_exports_bound_voices_cleans_stale_files_and_leaves_music_export_untouched() {
    let (directory, mut app, _log) = super::app();
    save_sfx(directory.path(), "Sting", &["c4 d4", "", "r4"]);
    let export_root = directory.path().join("export");
    fs::create_dir_all(&export_root).unwrap();
    fs::write(export_root.join("music.json"), b"{\"previous\":true}\n").unwrap();
    let folder = export_folder(directory.path(), "Sting");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("voice-7.mml"), b"stale").unwrap();
    fs::write(folder.join("notes.txt"), b"keep").unwrap();

    enter_sfx(&mut app);
    app.set_tab(Tab::Files);
    select_file_row(&mut app, FileKind::Sfx, "Sting");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Sting"));
    assert_eq!(app.sfx_ui.focus, SfxFocus::Neutral);

    ctrl_e(&mut app);
    assert_eq!(
        app.status_message(),
        Some("Exported export/sfx/Sting/voice-0.mml, export/sfx/Sting/voice-2.mml")
    );
    assert_eq!(fs::read(folder.join("voice-0.mml")).unwrap(), b"c4 d4");
    assert!(!folder.join("voice-1.mml").exists());
    assert_eq!(fs::read(folder.join("voice-2.mml")).unwrap(), b"r4");
    assert!(!folder.join("voice-7.mml").exists());
    assert_eq!(fs::read(folder.join("notes.txt")).unwrap(), b"keep");
    assert_eq!(
        fs::read(export_root.join("music.json")).unwrap(),
        b"{\"previous\":true}\n"
    );

    // Invalid bound draft refuses with Pyxel's error and leaves files intact.
    press(&mut app, KeyCode::Tab); // Neutral -> Text after Open
    paste(&mut app, " zzz");
    ctrl_e(&mut app);
    let status = app.status_message().expect("validation error");
    let expected = validate_voice("c4 d4 zzz").unwrap_err();
    assert!(status.contains(&expected), "{status} vs {expected}");
    assert_eq!(fs::read(folder.join("voice-0.mml")).unwrap(), b"c4 d4");
}
