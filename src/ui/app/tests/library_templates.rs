//! Template-file and self-contained-song behaviour on the Library pages: save
//! independence, Save from song / Apply to song, the zero-tone write refusals, and
//! the whole-library chord guards for Apply to song and Reset.

use ratatui::crossterm::event::KeyCode;

use super::{app, generated, press};
use crate::model::defaults::builtin_library;
use crate::model::note::DrumKey;
use crate::model::template::Template;
use crate::storage::{load_template, save_template, template_path};
use crate::ui::library::{self, LibraryFocus, Page};
use crate::ui::screen::Tab;
use crate::ui::test_support::{Call, draw};

fn with_pattern(app: &mut crate::ui::App) {
    app.new_song();
    app.new_empty_pattern();
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
}

fn save_template_named(
    directory: &std::path::Path,
    app: &mut crate::ui::App,
    name: &str,
    library: crate::model::library::Library,
) {
    save_template(&template_path(directory, name), &Template::new(library)).unwrap();
    crate::ui::configs::refresh(app);
    app.template_selection = app
        .templates
        .iter()
        .position(|row| row.name == name)
        .unwrap();
}

fn click_reset(app: &mut crate::ui::App) {
    app.set_tab(Tab::Library);
    library::show_page(app, Page::Tones);
    app.library.item = 0;
    app.library.focus = LibraryFocus::List;
    app.library.error = None;
    library::action_click(app, 3); // Reset.
}

#[test]
fn editing_a_library_item_then_save_writes_only_the_song_and_template_actions_are_independent() {
    let (directory, mut app, _log) = app();
    app.new_song();
    app.prompt_new_template();
    super::type_text(&mut app, "Kit");
    let path = template_path(directory.path(), "Kit");
    let before_template = std::fs::read(&path).unwrap();

    // Edit a library item through the Tones editor.
    app.set_tab(Tab::Library);
    library::show_page(&mut app, Page::Tones);
    let _buffer = draw(&mut app, 100, 30);
    let name = app.song.as_ref().unwrap().libraries.tones[0].name.clone();
    library::field_click(&mut app, 0);
    press(&mut app, KeyCode::Char('z'));
    assert_eq!(
        app.song.as_ref().unwrap().libraries.tones[0].name,
        format!("{name}z")
    );

    assert!(app.save_to("Song", None));
    assert_eq!(
        std::fs::read(&path).unwrap(),
        before_template,
        "Save writes only the song"
    );
    let song_file = std::fs::read(crate::storage::song_path(directory.path(), "Song")).unwrap();
    let decoded = crate::storage::decode_for_tests(&song_file);
    assert!(String::from_utf8_lossy(&decoded).contains(&format!("{name}z")));
}

#[test]
fn save_from_song_writes_the_template_and_apply_to_song_is_one_undo_step() {
    let (directory, mut app, _log) = app();
    app.new_song();
    app.prompt_new_template();
    super::type_text(&mut app, "Kit");
    app.template_selection = app
        .templates
        .iter()
        .position(|row| row.name == "Kit")
        .unwrap();

    app.song.as_mut().unwrap().libraries.tones[0].name = "edited".into();
    app.mark_edited();
    app.save_template_from_song();
    let path = template_path(directory.path(), "Kit");
    assert_eq!(
        load_template(&path).unwrap().libraries.tones[0].name,
        "edited"
    );

    app.song.as_mut().unwrap().libraries.tones[0].name = "other".into();
    let before = app.song.as_ref().unwrap().libraries.clone();
    let undo_depth = app.undo.len();
    app.apply_template_to_song();
    assert_eq!(app.song.as_ref().unwrap().libraries.tones[0].name, "edited");
    assert!(app.is_dirty());
    assert_eq!(app.undo.len(), undo_depth + 1, "one undo step");
    app.undo();
    assert_eq!(app.song.as_ref().unwrap().libraries, before);
}

#[test]
fn apply_to_song_refuses_a_template_missing_a_used_tone_or_drum_key_and_names_it() {
    let (directory, mut app, _log) = app();
    app.new_song();
    app.prompt_new_template();
    super::type_text(&mut app, "Kit");
    app.template_selection = 0;

    // Add a custom tone the template does not have and reference it from the generator.
    let mut custom = app.builtin.tones[0].clone();
    custom.id = 20;
    app.song.as_mut().unwrap().libraries.tones.push(custom);
    app.song.as_mut().unwrap().generator.melo_tone = 20;
    app.mark_edited();
    let before = app.song.as_ref().unwrap().clone();
    app.apply_template_to_song();
    assert_eq!(app.song.as_ref().unwrap(), &before, "state unchanged");
    assert!(
        app.status_message().unwrap().contains("tone id 20"),
        "{:?}",
        app.status_message()
    );

    // A template without drum key 7, as a valid file, is refused when a lane uses it.
    let mut library = builtin_library().unwrap();
    library.instruments.retain(|instrument| instrument.key != 7);
    for pattern in &mut library.drums {
        for cell in pattern.basic.iter_mut().chain(pattern.final_row.iter_mut()) {
            if *cell == Some(7) {
                *cell = None;
            }
        }
    }
    let path = template_path(directory.path(), "NoKey");
    save_template(&path, &Template::new(library)).unwrap();
    crate::ui::configs::refresh(&mut app);
    app.template_selection = app
        .templates
        .iter()
        .position(|row| row.name == "NoKey")
        .unwrap();
    app.new_song();
    app.new_empty_pattern();
    app.song.as_mut().unwrap().patterns[0].steps[0].drums.note =
        crate::model::note::LaneNote::DrumKey(DrumKey::new(7).unwrap());
    let before = app.song.as_ref().unwrap().clone();
    app.apply_template_to_song();
    assert_eq!(app.song.as_ref().unwrap(), &before);
    assert!(
        app.status_message().unwrap().contains("drum key 7"),
        "{:?}",
        app.status_message()
    );
}

#[test]
fn a_song_alone_in_an_empty_directory_opens_compiles_plays_and_exports() {
    let (directory, mut app, log) = app();
    super::seed_song(directory.path(), "Only");
    crate::ui::files::refresh(&mut app);
    let files_before: Vec<_> = std::fs::read_dir(directory.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(files_before.len(), 1, "only the song file");

    app.open_song_name("Only");
    assert!(app.song.is_some());
    generated(&mut app);
    app.toggle_song_transport();
    assert!(app.is_playing());
    app.stop_transport();
    assert!(
        log.borrow()
            .iter()
            .any(|call| matches!(call, Call::Play { .. }))
    );
    crate::ui::export::export(&mut app);
    assert!(directory.path().join("export").join("music.json").exists());
}

#[test]
fn a_zero_tone_library_refuses_save_save_as_and_save_from_song_and_auditions_silently() {
    let (directory, mut app, log) = app();
    app.new_song();
    app.prompt_new_template();
    super::type_text(&mut app, "Kit");
    app.template_selection = 0;
    app.song.as_mut().unwrap().libraries.tones.clear();
    app.mark_edited();
    assert!(!app.save_to("Empty", None));
    assert!(app.status_message().unwrap().contains("tones"));
    assert!(!crate::storage::song_path(directory.path(), "Empty").exists());

    app.prompt_save_as(None);
    super::type_text(&mut app, "As");
    assert!(app.dialog.is_some(), "Save As keeps the prompt open");
    assert!(app.status_message().unwrap().contains("tones"));
    assert!(!crate::storage::song_path(directory.path(), "As").exists());

    app.save_template_from_song();
    assert!(app.status_message().unwrap().contains("tones"));
    let template = load_template(&template_path(directory.path(), "Kit")).unwrap();
    assert!(!template.libraries.tones.is_empty(), "template untouched");

    log.borrow_mut().clear();
    app.selected_tone = Some(0);
    app.audition(28);
    assert!(log.borrow().is_empty(), "audition is a silent no-op");
    let _buffer = draw(&mut app, 100, 30);
    super::click(&mut app, 2, 28);
    assert!(log.borrow().is_empty());
}

#[test]
fn apply_to_song_is_refused_while_patterns_exist_when_progressions_would_change() {
    for case in ["rename", "bars", "add", "remove"] {
        let (directory, mut app, _log) = app();
        with_pattern(&mut app);
        let mut library = builtin_library().unwrap();
        match case {
            "rename" => library.chords[0].name = "Renamed".into(),
            "bars" => library.chords[0].bars += 1,
            "add" => {
                let mut extra = library.chords[0].clone();
                extra.id = library.chords.iter().map(|chord| chord.id).max().unwrap() + 1;
                extra.name = "Extra".into();
                library.chords.push(extra);
            }
            _ => {
                library.chords.pop();
            }
        }
        save_template_named(directory.path(), &mut app, "Changed", library);
        let before = app.song.clone();
        app.apply_template_to_song();
        assert_eq!(
            app.song, before,
            "{case}: refusal leaves the song unchanged"
        );
        assert!(
            app.status_message()
                .unwrap()
                .contains("clear the pattern pool first"),
            "{case}: {:?}",
            app.status_message()
        );
        assert!(
            !app.is_dirty(),
            "{case}: refusal does not mark the song dirty"
        );
        assert!(
            app.undo.is_empty(),
            "{case}: refusal pushes no undo snapshot"
        );
    }
}

#[test]
fn apply_to_song_applies_non_chord_changes_while_patterns_exist_when_progressions_are_identical() {
    let (directory, mut app, _log) = app();
    with_pattern(&mut app);
    let mut library = builtin_library().unwrap();
    library.tones[0].name = "Applied".into();
    save_template_named(directory.path(), &mut app, "Identical", library);

    app.apply_template_to_song();
    assert_eq!(
        app.song.as_ref().unwrap().libraries.tones[0].name,
        "Applied",
        "non-chord library changes still apply"
    );
    assert!(
        app.status_message().unwrap().contains("Applied template"),
        "{:?}",
        app.status_message()
    );
    assert!(app.is_dirty());
    assert_eq!(app.undo.len(), 1, "one undo step");
}

#[test]
fn apply_to_song_ignores_progression_order_while_patterns_exist() {
    let (directory, mut app, _log) = app();
    with_pattern(&mut app);
    let mut library = builtin_library().unwrap();
    library.chords.reverse();
    library.tones[0].name = "Applied".into();
    let reversed_ids: Vec<_> = library.chords.iter().map(|chord| chord.id).collect();
    save_template_named(directory.path(), &mut app, "Reordered", library);

    app.apply_template_to_song();
    let song = app.song.as_ref().unwrap();
    assert_eq!(song.libraries.tones[0].name, "Applied");
    assert_eq!(
        song.libraries
            .chords
            .iter()
            .map(|chord| chord.id)
            .collect::<Vec<_>>(),
        reversed_ids,
        "an ordering-only difference counts as identical and the template applies"
    );
}

#[test]
fn apply_to_song_applies_progressions_changes_when_the_pattern_pool_is_empty() {
    let (directory, mut app, _log) = app();
    app.new_song();
    let mut library = builtin_library().unwrap();
    library.chords[0].name = "Renamed".into();
    save_template_named(directory.path(), &mut app, "Renamed", library);
    let undo_depth = app.undo.len();

    app.apply_template_to_song();
    assert_eq!(
        app.song.as_ref().unwrap().libraries.chords[0].name,
        "Renamed"
    );
    assert!(app.is_dirty());
    assert_eq!(app.undo.len(), undo_depth + 1, "one undo step");
}

#[test]
fn reset_is_refused_while_patterns_exist_when_progressions_would_change() {
    for case in ["rename", "bars", "remove"] {
        let (_directory, mut app, _log) = app();
        with_pattern(&mut app);
        match case {
            // Reset would merely restore the built-in name: still an edit.
            "rename" => app.song.as_mut().unwrap().libraries.chords[0].name = "Edited".into(),
            "bars" => app.song.as_mut().unwrap().libraries.chords[0].bars += 1,
            _ => {
                app.song.as_mut().unwrap().libraries.chords.pop();
            }
        }
        let before = app.song.clone();
        click_reset(&mut app);
        assert_eq!(
            app.song, before,
            "{case}: refusal leaves the song unchanged"
        );
        assert!(
            app.library
                .error
                .as_deref()
                .unwrap()
                .contains("clear the pattern pool first"),
            "{case}: {:?}",
            app.library.error
        );
        assert!(
            !app.is_dirty(),
            "{case}: refusal does not mark the song dirty"
        );
        assert!(
            app.undo.is_empty(),
            "{case}: refusal pushes no undo snapshot"
        );
    }
}

#[test]
fn reset_applies_non_chord_changes_while_patterns_exist_when_progressions_are_identical() {
    let (_directory, mut app, _log) = app();
    with_pattern(&mut app);
    let builtin_name = app.builtin.tones[0].name.clone();
    app.song.as_mut().unwrap().libraries.tones[0].name = "edited".into();

    click_reset(&mut app);
    assert_eq!(
        app.song.as_ref().unwrap().libraries.tones[0].name,
        builtin_name,
        "non-chord library changes still apply"
    );
    assert!(app.library.error.is_none());
    assert!(app.is_dirty());
    assert_eq!(app.undo.len(), 1, "one undo step");
}

#[test]
fn reset_ignores_progression_order_while_patterns_exist() {
    let (_directory, mut app, _log) = app();
    with_pattern(&mut app);
    let builtin_name = app.builtin.tones[0].name.clone();
    app.song.as_mut().unwrap().libraries.chords.reverse();
    app.song.as_mut().unwrap().libraries.tones[0].name = "edited".into();

    click_reset(&mut app);
    assert_eq!(
        app.song.as_ref().unwrap().libraries.tones[0].name,
        builtin_name
    );
    assert!(app.library.error.is_none());
    let ids: Vec<_> = app
        .song
        .as_ref()
        .unwrap()
        .libraries
        .chords
        .iter()
        .map(|chord| chord.id)
        .collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    assert_eq!(
        ids, sorted,
        "an ordering-only difference counts as identical and Reset applies"
    );
}

#[test]
fn reset_applies_progressions_changes_when_the_pattern_pool_is_empty() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let builtin = app.builtin.chords[0].clone();
    let song_libraries = app.song.as_mut().unwrap();
    song_libraries.libraries.chords[0].name = "Edited".into();
    song_libraries.libraries.chords[0].bars += 1;

    click_reset(&mut app);
    assert_eq!(
        app.song.as_ref().unwrap().libraries.chords[0].name,
        builtin.name
    );
    assert_eq!(
        app.song.as_ref().unwrap().libraries.chords[0].bars,
        builtin.bars
    );
    assert!(app.library.error.is_none());
}
