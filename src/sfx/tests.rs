//! SFX service and storage seam tests.

use std::fs;

use pyxel::Sound;

use super::document::{SfxDocument, validate_voice};
use super::service::SfxService;
use super::storage::{
    SFX_DIR, SFX_EXTENSION, SFX_FORMAT, SFX_VERSION, list_sfx, load_sfx, sfx_path,
};

fn workspace() -> tempfile::TempDir {
    tempfile::tempdir().expect("temp dir")
}

fn saved_shape(value: &serde_json::Value) -> (&str, u64, Vec<&str>) {
    (
        value["format"].as_str().expect("format string"),
        value["version"].as_u64().expect("version number"),
        value["voices"]
            .as_array()
            .expect("voices array")
            .iter()
            .map(|voice| voice.as_str().expect("voice string"))
            .collect(),
    )
}

#[test]
fn new_document_is_clean_with_one_empty_voice() {
    let directory = workspace();
    let service = SfxService::new(directory.path());
    assert_eq!(service.voice_count(), 1);
    assert_eq!(service.voices(), &["".to_owned()]);
    assert_eq!(service.filename(), None);
    assert!(!service.is_dirty());
    assert!(service.validate().is_ok(), "empty MML is valid Pyxel MML");
}

#[test]
fn voices_are_bounded_one_to_four_and_edits_mark_dirty_only_on_change() {
    let directory = workspace();
    let mut service = SfxService::new(directory.path());
    assert!(!service.set_voice_text(0, String::new()).unwrap());
    assert!(!service.is_dirty());
    assert!(service.set_voice_text(0, "t120 c4".into()).unwrap());
    assert!(service.is_dirty());

    let mut document = SfxDocument::new();
    for expected in 1..=3 {
        assert_eq!(document.add_voice().unwrap(), expected);
    }
    assert_eq!(document.voices().len(), 4);
    assert!(document.add_voice().is_err(), "fifth voice refused");
    assert!(SfxDocument::from_voices(vec![String::new(); 0]).is_err());
    assert!(SfxDocument::from_voices(vec![String::new(); 5]).is_err());

    let mut service = SfxService::new(directory.path());
    service.add_voice().unwrap();
    service.set_voice_text(1, "c4".into()).unwrap();
    assert!(service.remove_voice(0).is_ok());
    assert_eq!(service.voice_count(), 1);
    assert!(service.remove_voice(0).is_err(), "last voice stays");
}

#[test]
fn validation_uses_pyxels_exact_mml_errors() {
    for code in [
        "t120 c4 d4 e4",
        "",
        "T 120 r4 l8 c#4&d4",
        "@env1{127, 10, 64} @0 c4",
    ] {
        assert!(validate_voice(code).is_ok(), "{code:?} must be valid");
    }
    for code in ["c4 zzz", "@ ENV1{1} c4", "[c4 d4", "T0 c4"] {
        let expected = Sound::new().lock().unwrap().set_mml(code).unwrap_err();
        assert_eq!(validate_voice(code).unwrap_err(), expected, "{code:?}");
    }
    let mut document = SfxDocument::from_voices(vec!["c4".into(), "c4 zzz".into()]).unwrap();
    let error = document.validate().unwrap_err();
    assert_eq!(
        error.message(),
        format!("voice 2: {}", validate_voice("c4 zzz").unwrap_err())
    );
    document.set_voice(1, "d4".into());
    assert!(document.validate().is_ok());
}

#[test]
fn saved_sfx_is_plain_json_in_the_sfx_folder_with_unknown_fields_ignored() {
    let directory = workspace();
    let mut service = SfxService::new(directory.path());
    service.set_voice_text(0, "t120 c4".into()).unwrap();
    service.add_voice().unwrap();
    service.set_voice_text(1, "r4".into()).unwrap();
    service.save_as("Sting", true).unwrap();

    let path = sfx_path(directory.path(), "Sting");
    assert_eq!(
        path,
        directory.path().join(SFX_DIR).join("Sting.bgmrat-sfx")
    );
    let bytes = fs::read(&path).unwrap();
    assert!(!bytes.starts_with(&[0x1f, 0x8b]), "plain JSON, not gzip");
    let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        saved_shape(&value),
        (SFX_FORMAT, u64::from(SFX_VERSION), vec!["t120 c4", "r4"])
    );

    // Unknown extra top-level fields stay ignored on load.
    let mut with_extra = value.clone();
    with_extra["future_field"] = serde_json::json!({"anything": true});
    fs::write(&path, serde_json::to_vec(&with_extra).unwrap()).unwrap();
    let loaded = SfxService::open(directory.path(), "Sting").unwrap();
    assert_eq!(loaded.voices(), &["t120 c4".to_owned(), "r4".to_owned()]);
    assert_eq!(loaded.filename(), Some("Sting"));
    assert!(!loaded.is_dirty());
}

#[test]
fn listing_reads_only_sfx_documents_and_missing_folder_is_empty() {
    let directory = workspace();
    assert!(list_sfx(directory.path()).unwrap().is_empty());

    let mut service = SfxService::new(directory.path());
    service.set_voice_text(0, "c4".into()).unwrap();
    service.save_as("Beta", true).unwrap();
    service.new_document();
    service.save_as("alpha", true).unwrap();
    fs::write(directory.path().join("song.bgmrat"), b"{}").unwrap();
    fs::create_dir_all(directory.path().join(SFX_DIR).join("folder.bgmrat-sfx")).unwrap();
    fs::write(directory.path().join(SFX_DIR).join("notes.txt"), b"ignored").unwrap();

    let names: Vec<String> = service
        .list()
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["alpha", "Beta"]);
    assert_eq!(
        sfx_path(directory.path(), "alpha").extension().unwrap(),
        SFX_EXTENSION
    );
}

#[test]
fn malformed_or_invalid_files_fail_load_and_leave_state_untouched() {
    let directory = workspace();
    let sfx_dir = directory.path().join(SFX_DIR);
    fs::create_dir_all(&sfx_dir).unwrap();
    let good = serde_json::json!({
        "format": SFX_FORMAT,
        "version": SFX_VERSION,
        "voices": ["t120 c4"],
    });
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("missing", b"{}".to_vec()),
        (
            "wrong-format",
            serde_json::json!({"format": "other", "version": 1, "voices": ["c4"]})
                .to_string()
                .into_bytes(),
        ),
        (
            "wrong-version",
            serde_json::json!({"format": SFX_FORMAT, "version": 2, "voices": ["c4"]})
                .to_string()
                .into_bytes(),
        ),
        (
            "version-string",
            serde_json::json!({"format": SFX_FORMAT, "version": "1", "voices": ["c4"]})
                .to_string()
                .into_bytes(),
        ),
        (
            "voices-missing",
            serde_json::json!({"format": SFX_FORMAT, "version": 1})
                .to_string()
                .into_bytes(),
        ),
        (
            "voices-type",
            serde_json::json!({"format": SFX_FORMAT, "version": 1, "voices": "c4"})
                .to_string()
                .into_bytes(),
        ),
        (
            "voice-type",
            serde_json::json!({"format": SFX_FORMAT, "version": 1, "voices": [4]})
                .to_string()
                .into_bytes(),
        ),
        (
            "zero-voices",
            serde_json::json!({"format": SFX_FORMAT, "version": 1, "voices": []})
                .to_string()
                .into_bytes(),
        ),
        (
            "five-voices",
            serde_json::json!({"format": SFX_FORMAT, "version": 1, "voices": ["","","","",""]})
                .to_string()
                .into_bytes(),
        ),
        (
            "invalid-mml",
            serde_json::json!({"format": SFX_FORMAT, "version": 1, "voices": ["c4 zzz"]})
                .to_string()
                .into_bytes(),
        ),
        ("not-json", b"{not json".to_vec()),
    ];
    fs::write(
        sfx_dir.join("good.bgmrat-sfx"),
        serde_json::to_vec(&good).unwrap(),
    )
    .unwrap();

    let mut service = SfxService::new(directory.path());
    service.set_voice_text(0, "c4 d4".into()).unwrap();
    service.save_as("Current", true).unwrap();
    service.set_voice_text(0, "edited".into()).unwrap();
    let before = service.clone();

    for (name, bytes) in cases {
        fs::write(sfx_dir.join(format!("{name}.bgmrat-sfx")), bytes).unwrap();
        let error = service.open_into(name).unwrap_err();
        assert!(!error.message().is_empty(), "{name}");
        assert_eq!(service, before, "{name}: state untouched");
        assert!(SfxService::open(directory.path(), name).is_err(), "{name}");
    }

    // Direct load also validates the exact Pyxel error.
    let invalid = sfx_dir.join("bad.bgmrat-sfx");
    fs::write(
        &invalid,
        serde_json::to_vec(&serde_json::json!({
            "format": SFX_FORMAT, "version": 1, "voices": ["c4 zzz"]
        }))
        .unwrap(),
    )
    .unwrap();
    let error = load_sfx(&invalid).unwrap_err();
    assert!(
        error
            .message()
            .contains(&validate_voice("c4 zzz").unwrap_err()),
        "{error:?}"
    );
}

#[test]
fn save_validates_every_voice_and_writes_atomically() {
    let directory = workspace();
    let mut service = SfxService::new(directory.path());
    service.set_voice_text(0, "t120 c4".into()).unwrap();
    let path = sfx_path(directory.path(), "bad:name");
    let error = service.save_as("bad:name", true).unwrap_err();
    assert!(error.message().starts_with("sfx name"), "{error:?}");
    assert!(!path.exists());

    service.save_as("Sting", true).unwrap();
    service.set_voice_text(0, "c4 zzz".into()).unwrap();
    let previous = fs::read(sfx_path(directory.path(), "Sting")).unwrap();
    let error = service.save_as("Sting", true).unwrap_err();
    assert!(error.message().contains("MML:"), "{error:?}");
    assert_eq!(
        fs::read(sfx_path(directory.path(), "Sting")).unwrap(),
        previous
    );
    assert!(service.is_dirty(), "failed save keeps dirty");
    assert_eq!(service.filename(), Some("Sting"));

    // A directory at the temp path fails the atomic rename, preserving bytes.
    service.set_voice_text(0, "c4 d4".into()).unwrap();
    let temp = sfx_path(directory.path(), "Sting").with_file_name("Sting.bgmrat-sfx.tmp");
    fs::create_dir_all(&temp).unwrap();
    let error = service.save().unwrap_err();
    assert!(error.message().contains("writing"), "{error:?}");
    assert_eq!(
        fs::read(sfx_path(directory.path(), "Sting")).unwrap(),
        previous
    );
    assert!(service.is_dirty());
    fs::remove_dir(&temp).unwrap();

    assert_eq!(service.save().unwrap(), "Sting");
    assert!(!service.is_dirty());
}

#[test]
fn save_as_needs_overwrite_for_another_existing_file_and_rebinds_only_on_success() {
    let directory = workspace();
    let mut service = SfxService::new(directory.path());
    service.set_voice_text(0, "c4".into()).unwrap();
    service.save_as("One", true).unwrap();
    service.set_voice_text(0, "d4".into()).unwrap();
    let dirty_before = service.is_dirty();

    let error = service.save_as("bad:name", true).unwrap_err();
    assert_eq!(service.filename(), Some("One"));
    assert_eq!(service.is_dirty(), dirty_before, "bad name leaves state");
    assert!(error.message().starts_with("sfx name"));

    let mut other = SfxService::new(directory.path());
    other.set_voice_text(0, "e4".into()).unwrap();
    other.save_as("Other", true).unwrap();

    let error = service.save_as("Other", false).unwrap_err();
    assert!(matches!(error, super::SfxError::ConfirmationNeeded { .. }));
    assert_eq!(service.filename(), Some("One"));
    assert!(service.is_dirty());
    assert_eq!(
        SfxService::open(directory.path(), "Other")
            .unwrap()
            .voices(),
        &["e4".to_owned()]
    );

    service.save_as("Other", true).unwrap();
    assert_eq!(service.filename(), Some("Other"));
    assert!(!service.is_dirty());
    assert_eq!(
        SfxService::open(directory.path(), "Other")
            .unwrap()
            .voices(),
        &["d4".to_owned()]
    );
}

#[test]
fn close_resets_to_a_new_untitled_clean_one_voice_document() {
    let directory = workspace();
    let mut service = SfxService::new(directory.path());
    service.add_voice().unwrap();
    service.set_voice_text(0, "c4".into()).unwrap();
    service.save_as("Gone", true).unwrap();
    service.close();
    let fresh = SfxService::new(directory.path());
    assert_eq!(service, fresh);
}
