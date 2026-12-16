//! Songs and Configs page behaviour, dirty prompts and Save As.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, generated, press, press_with, retype, type_text};
use crate::storage::{load_song, song_path, template_path};
use crate::ui::dialog::{Dialog, TextAction};
use crate::ui::screen::Tab;

#[test]
fn renaming_and_deleting_a_song_file_updates_the_list_without_touching_state() {
    let (directory, mut app, _log) = app();
    super::seed_song(directory.path(), "Alpha");
    super::seed_song(directory.path(), "Beta");
    crate::ui::songs::refresh(&mut app);
    app.open_song_name("Beta");
    app.set_tab(Tab::Songs);
    let before = app.song.clone();
    assert_eq!(app.filename(), Some("Beta"));

    app.song_selection = 0; // Alpha
    press(&mut app, KeyCode::F(2));
    retype(&mut app, "renamed");
    assert!(song_path(directory.path(), "renamed").exists());
    assert!(!song_path(directory.path(), "Alpha").exists());
    assert!(app.songs.iter().any(|row| row.name == "renamed"));
    assert_eq!(app.song, before, "open song untouched");
    assert_eq!(app.filename(), Some("Beta"), "the other file is still open");
    assert!(!app.is_dirty());

    app.song_selection = app
        .songs
        .iter()
        .position(|row| row.name == "renamed")
        .unwrap();
    press(&mut app, KeyCode::Delete);
    assert!(app.dialog.is_some(), "delete asks for confirmation");
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(!song_path(directory.path(), "renamed").exists());
    assert!(app.songs.iter().all(|row| row.name != "renamed"));
    assert_eq!(app.song, before);
}

#[test]
fn renaming_the_open_song_rebinds_it_without_touching_the_document() {
    let (directory, mut app, _log) = app();
    super::seed_song(directory.path(), "Open");
    crate::ui::songs::refresh(&mut app);
    app.open_song_name("Open");
    app.set_tab(Tab::Songs);
    let before = app.song.clone();

    press(&mut app, KeyCode::F(2));
    retype(&mut app, "moved");
    assert!(song_path(directory.path(), "moved").exists());
    assert!(!song_path(directory.path(), "Open").exists());
    assert_eq!(app.song, before, "the document itself is untouched");
    assert_eq!(
        app.filename(),
        Some("moved"),
        "renaming the open song updates its saved-file binding"
    );
    assert!(!app.is_dirty());
    assert!(load_song(&song_path(directory.path(), "moved")).is_ok());
}

#[test]
fn deleting_the_open_song_leaves_it_open_untitled_and_unsaved() {
    let (directory, mut app, _log) = app();
    super::seed_song(directory.path(), "Open");
    crate::ui::songs::refresh(&mut app);
    app.open_song_name("Open");
    app.set_tab(Tab::Songs);
    let before = app.song.clone();
    assert!(!app.is_dirty());

    press(&mut app, KeyCode::Delete);
    assert!(app.dialog.is_some(), "delete asks for confirmation");
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(!song_path(directory.path(), "Open").exists());
    assert_eq!(app.song, before, "the document stays open");
    assert_eq!(app.filename(), None, "the binding is cleared");
    assert!(app.is_dirty(), "an untitled document is unsaved");
}

#[test]
fn save_as_onto_an_existing_song_asks_before_overwriting() {
    let (directory, mut app, _log) = app();
    super::seed_song(directory.path(), "Target");
    let target_before = std::fs::read(song_path(directory.path(), "Target")).unwrap();

    app.prompt_save_as(None);
    type_text(&mut app, "Target");
    assert!(
        app.dialog.is_some(),
        "an existing target raises the overwrite confirm"
    );
    assert_eq!(
        std::fs::read(song_path(directory.path(), "Target")).unwrap(),
        target_before,
        "nothing is overwritten before confirmation"
    );
    assert_eq!(app.filename(), None);

    press(&mut app, KeyCode::Esc);
    assert!(app.dialog.is_none(), "cancel closes the confirm");
    assert_eq!(
        std::fs::read(song_path(directory.path(), "Target")).unwrap(),
        target_before,
        "cancel overwrites nothing"
    );

    app.prompt_save_as(None);
    type_text(&mut app, "Target");
    press(&mut app, KeyCode::Left); // Overwrite
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_none(), "confirm closes the dialog");
    assert_eq!(app.filename(), Some("Target"));
    assert!(!app.is_dirty());
    assert_eq!(app.status_message(), Some("Saved"));
}

#[test]
fn every_invalid_song_file_leaves_the_open_document_untouched() {
    let (directory, mut app, _log) = app();
    super::seed_song(directory.path(), "Good");
    crate::ui::songs::refresh(&mut app);
    app.open_song_name("Good");
    let before = app.song.clone();
    let good = serde_json::to_vec(app.song.as_ref().unwrap()).unwrap();
    // A prior edit: the refused opens below must not discard its undo snapshot.
    app.push_undo();
    app.song.as_mut().unwrap().metadata.title = "Edited".into();
    let edited = app.song.clone();

    let cases = vec![
        ("Malformed", b"not json".to_vec()),
        ("Corrupt", corrupt_gzip(b"not json")),
        (
            "Format",
            altered(&good, |song| song["format"] = "other".into()),
        ),
        ("Version", altered(&good, |song| song["version"] = 2.into())),
        (
            "Invalid",
            altered(&good, |song| song["arrangement"] = vec![999].into()),
        ),
    ];
    for (name, bytes) in &cases {
        std::fs::write(song_path(directory.path(), name), bytes).unwrap();
    }
    crate::ui::songs::refresh(&mut app);
    app.set_tab(Tab::Songs);

    for (name, _) in &cases {
        app.song_selection = app.songs.iter().position(|row| row.name == *name).unwrap();
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.song, edited, "{name} swapped the open document");
        assert_eq!(app.filename(), Some("Good"));
        assert_eq!(app.tab(), Tab::Songs, "{name} switched the tab");
        assert!(!app.is_dirty());
        let message = app.status_message().expect("the failure is shown");
        assert!(message.contains(name), "{name}: {message}");
        if *name == "Corrupt" {
            assert!(message.starts_with("cannot decompress"), "{message}");
        }
    }

    app.undo();
    assert_eq!(app.song, before, "the prior edit still reverts");
}

fn altered(bytes: &[u8], change: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let mut song: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    change(&mut song);
    serde_json::to_vec(&song).unwrap()
}

/// A gzip stream whose trailer is corrupted, so the open path must refuse it as a
/// decompression failure rather than a parse failure.
fn corrupt_gzip(payload: &[u8]) -> Vec<u8> {
    let mut bytes = crate::storage::encode_for_tests(payload);
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    bytes
}

#[test]
fn song_and_template_rows_are_built_from_the_compressed_files() {
    let (directory, mut app, _log) = app();
    generated(&mut app);
    app.song.as_mut().unwrap().metadata.title = "Tune".into();
    assert!(app.save_to("Tune", None));
    let saved = load_song(&song_path(directory.path(), "Tune")).unwrap();

    crate::ui::songs::refresh(&mut app);
    let row = app
        .songs
        .iter()
        .find(|row| row.name == "Tune")
        .expect("the saved song is listed");
    assert_eq!(row.title, "Tune");
    assert_eq!(row.bpm, Some(28800 / saved.generator.speed.max(1)));
    assert_eq!(row.bars, saved.arrangement.len());
    assert_eq!(row.patterns, saved.patterns.len());
    assert!(row.bars > 0, "{row:?}");
    assert!(row.patterns > 0, "{row:?}");

    app.prompt_new_template();
    type_text(&mut app, "Kit");
    crate::ui::configs::refresh(&mut app);
    let row = app
        .templates
        .iter()
        .find(|row| row.name == "Kit")
        .expect("the saved template is listed");
    assert_eq!(row.counts, "8/24/8/8/63/16/6");
}

#[test]
fn quitting_with_a_dirty_song_offers_save_discard_cancel_and_cancel_aborts() {
    let (directory, mut app, _log) = app();
    super::seed_song(directory.path(), "Dirty");
    app.open_song_name("Dirty");
    app.mark_edited();

    press_with(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    assert!(app.dialog.is_some());
    press(&mut app, KeyCode::Esc);
    assert!(!app.should_quit(), "Cancel aborts the quit");
    assert!(app.dialog.is_none());

    press_with(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert!(app.should_quit());

    // Save from the prompt writes the song and then quits.
    let (directory, mut app, _log) = super::app();
    super::seed_song(directory.path(), "SaveMe");
    app.open_song_name("SaveMe");
    app.mark_edited();
    press_with(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Left); // Save
    press(&mut app, KeyCode::Enter);
    assert!(app.should_quit());
}

#[test]
fn the_quit_dialog_draws_its_options_below_the_prompt() {
    use crate::ui::test_support::{draw, row_text};

    let (directory, mut app, _log) = app();
    super::seed_song(directory.path(), "Dirty");
    app.open_song_name("Dirty");
    app.mark_edited();
    press_with(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);

    let buffer = draw(&mut app, 100, 30);
    let rows: Vec<String> = (0..30).map(|y| row_text(&buffer, y)).collect();
    let options = rows
        .iter()
        .find(|text| text.contains("Discard"))
        .expect("the options row is drawn");
    assert!(options.contains("Save"), "{options}");
    assert!(options.contains("Cancel"), "{options}");
}

#[test]
fn opening_another_song_while_dirty_prompts_and_cancel_keeps_the_document() {
    let (directory, mut app, _log) = app();
    super::seed_song(directory.path(), "First");
    super::seed_song(directory.path(), "Second");
    crate::ui::songs::refresh(&mut app);
    app.open_song_name("First");
    app.set_tab(Tab::Songs);
    app.mark_edited();
    let before = app.song.clone();

    app.song_selection = app
        .songs
        .iter()
        .position(|row| row.name == "Second")
        .unwrap();
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_some(), "dirty open prompt");
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.filename(), Some("First"));
    assert_eq!(app.song, before);
    assert_eq!(app.tab(), Tab::Songs, "Cancel stays on the Songs tab");
    assert!(app.is_dirty());

    app.song_selection = app
        .songs
        .iter()
        .position(|row| row.name == "Second")
        .unwrap();
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Left); // Discard
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.filename(), Some("Second"));
    assert_eq!(app.tab(), Tab::Song);
    assert!(!app.is_dirty());
}

#[test]
fn pressing_enter_on_a_song_loads_it_and_switches_to_the_song_tab() {
    let (directory, mut app, _log) = app();
    super::seed_song(directory.path(), "Pick");
    crate::ui::songs::refresh(&mut app);
    app.set_tab(Tab::Songs);

    app.song_selection = app.songs.iter().position(|row| row.name == "Pick").unwrap();
    press(&mut app, KeyCode::Enter);

    assert_eq!(app.filename(), Some("Pick"));
    assert_eq!(app.tab(), Tab::Song);
    assert_eq!(app.status_message(), Some("Loaded"));
}

#[test]
fn creating_a_song_while_dirty_prompts_and_cancel_keeps_the_document() {
    let (directory, mut app, _log) = app();
    super::seed_song(directory.path(), "Keep");
    crate::ui::songs::refresh(&mut app);
    app.open_song_name("Keep");
    app.mark_edited();
    let before = app.song.clone();

    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert!(app.dialog.is_some(), "dirty new prompt");
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.song, before);
    assert_eq!(app.filename(), Some("Keep"));
}

#[test]
fn save_as_with_ctrl_shift_s_writes_the_named_file() {
    let (directory, mut app, _log) = app();
    app.new_song();
    app.mark_edited();
    press_with(
        &mut app,
        KeyCode::Char('S'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    assert!(app.dialog.is_some(), "Save As prompt");
    type_text(&mut app, "AsSong");
    assert!(song_path(directory.path(), "AsSong").exists());
    assert_eq!(app.filename(), Some("AsSong"));
    assert!(!app.is_dirty());
    assert_eq!(app.status_message(), Some("Saved"));
}

#[test]
fn saving_and_loading_report_saved_and_loaded() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    press_with(&mut app, KeyCode::Char('s'), KeyModifiers::CONTROL);
    assert!(
        app.dialog.is_some(),
        "no filename yet, so Save asks for one"
    );
    press(&mut app, KeyCode::Esc);
    app.save_to("Named", None);
    assert_eq!(app.status_message(), Some("Saved"));
    app.open_song_name("Named");
    assert_eq!(app.status_message(), Some("Loaded"));
}

#[test]
fn configs_new_refuses_an_existing_name_with_an_inline_error_and_writes_one_file() {
    let (directory, mut app, _log) = app();
    app.tab = Tab::Configs;
    app.prompt_new_template();
    type_text(&mut app, "Kit");
    let path = template_path(directory.path(), "Kit");
    assert!(path.exists());
    assert!(app.dialog.is_none(), "the prompt closed on success");
    assert!(app.templates.iter().any(|row| row.name == "Kit"));

    app.prompt_new_template();
    type_text(&mut app, "Kit");
    assert!(app.dialog.is_some(), "existing name keeps the prompt open");
    assert!(
        app.status_message()
            .is_some_and(|message| message.contains("already exists")),
        "{:?}",
        app.status_message()
    );
    assert!(path.exists());
}

#[test]
fn configs_rename_and_delete_touch_only_files() {
    let (directory, mut app, _log) = app();
    app.prompt_new_template();
    type_text(&mut app, "Old");
    assert!(template_path(directory.path(), "Old").exists());

    app.template_selection = app
        .templates
        .iter()
        .position(|row| row.name == "Old")
        .unwrap();
    app.prompt_rename_template();
    retype(&mut app, "kit2");
    assert!(template_path(directory.path(), "kit2").exists());
    assert!(!template_path(directory.path(), "Old").exists());

    app.template_selection = app
        .templates
        .iter()
        .position(|row| row.name == "kit2")
        .unwrap();
    app.prompt_delete_template();
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(!template_path(directory.path(), "kit2").exists());
    assert!(app.templates.is_empty());
}

#[test]
fn a_rename_to_an_existing_song_is_refused_inline() {
    let (directory, mut app, _log) = app();
    super::seed_song(directory.path(), "One");
    super::seed_song(directory.path(), "Two");
    crate::ui::songs::refresh(&mut app);
    app.set_tab(Tab::Songs);
    app.song_selection = 0;
    press(&mut app, KeyCode::F(2));
    retype(&mut app, "two");
    assert!(app.dialog.is_some(), "collision keeps the prompt");
    assert!(app.status_message().unwrap().contains("already exists"));
    assert!(song_path(directory.path(), "One").exists());
}

#[test]
fn a_text_dialog_clears_its_error_on_edit_and_reraises_it_on_a_failing_commit() {
    let (directory, mut app, _log) = app();
    super::seed_song(directory.path(), "One");
    super::seed_song(directory.path(), "Two");
    crate::ui::songs::refresh(&mut app);
    app.set_tab(Tab::Songs);
    app.song_selection = 0;
    press(&mut app, KeyCode::F(2));
    retype(&mut app, "two");

    let dialog_error = |app: &crate::ui::App| match &app.dialog {
        Some(Dialog::Text { error, .. }) => error.clone(),
        _ => None,
    };
    let error = dialog_error(&app).expect("collision shows an inline error");
    assert!(error.contains("already exists"), "error shown: {error}");

    press(&mut app, KeyCode::F(1));
    assert!(
        dialog_error(&app).is_some(),
        "an ignored key leaves the error"
    );

    press(&mut app, KeyCode::Backspace);
    assert!(app.dialog.is_some(), "dialog stays open after the edit");
    assert_eq!(dialog_error(&app), None, "an edit clears the error");

    press(&mut app, KeyCode::Char('o'));
    press(&mut app, KeyCode::Enter);
    let error = dialog_error(&app).expect("a still-failing commit re-raises the error");
    assert!(error.contains("already exists"), "error shown: {error}");
    assert!(song_path(directory.path(), "One").exists());
}

#[test]
fn n_opens_the_new_template_dialog_and_insert_is_inert_on_configs() {
    let (_directory, mut app, _log) = app();
    app.tab = Tab::Configs;

    press(&mut app, KeyCode::Insert);
    assert!(app.dialog.is_none(), "Insert opens nothing on Configs");

    press(&mut app, KeyCode::Char('n'));
    match app
        .dialog
        .as_ref()
        .expect("n opens the New-template dialog")
    {
        Dialog::Text { title, action, .. } => {
            assert_eq!(title, "New template name");
            assert_eq!(*action, TextAction::NewTemplate);
        }
        other => panic!("expected a text dialog, got {other:?}"),
    }
    press(&mut app, KeyCode::Esc);
    assert!(app.dialog.is_none(), "Esc closes the dialog");

    press(&mut app, KeyCode::Char('N'));
    assert!(app.dialog.is_some(), "uppercase N opens it too");
    press(&mut app, KeyCode::Esc);
}
