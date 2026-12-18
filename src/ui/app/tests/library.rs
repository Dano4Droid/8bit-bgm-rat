//! Ticket 10: the seven Library editors, list actions, reference guards and Reset.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, click, press, press_with};
use crate::model::chord::{ChordEntry, ChordMask};
use crate::model::song::Song;
use crate::ui::library::{self, LibraryFocus, Page};
use crate::ui::screen::Tab;
use crate::ui::test_support::{Call, draw, row_text};

fn on_page(app: &mut crate::ui::App, page: Page, item: usize) {
    app.set_tab(Tab::Library);
    library::show_page(app, page);
    app.library.item = item;
    app.library.focus = LibraryFocus::List;
    app.library.error = None;
}

fn song(app: &crate::ui::App) -> &Song {
    app.song.as_ref().expect("song")
}

#[test]
fn every_sub_page_renders_its_editor_inside_the_content_area() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.set_tab(Tab::Library);
    for page in Page::ALL {
        library::show_page(&mut app, page);
        let buffer = draw(&mut app, 100, 30);
        let content: String = (2u16..26).map(|y| row_text(&buffer, y)).collect();
        assert!(content.contains(page.label()), "{page:?}: {content}");
        assert!(content.contains("name"), "{page:?}: {content}");
        assert!(content.contains("Add"), "{page:?}: {content}");
        assert!(
            row_text(&buffer, 26).contains('▄') || row_text(&buffer, 26).contains('▀'),
            "{page:?} keeps the strip"
        );
    }
}

#[test]
fn a_form_click_focuses_a_row_and_name_rows_use_the_shared_editor() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.set_tab(Tab::Library);
    library::show_page(&mut app, Page::Tones);
    let original = song(&app).libraries.tones[0].name.clone();
    let _buffer = draw(&mut app, 100, 30);

    // The editor's first inner row is the name row.
    click(&mut app, 50, 4);
    assert_eq!(app.library.focus, LibraryFocus::Editor);
    assert_eq!(app.library.row, 0);
    press(&mut app, KeyCode::Char('x'));
    assert_eq!(song(&app).libraries.tones[0].name, format!("{original}x"));
    press(&mut app, KeyCode::Backspace);
    assert_eq!(song(&app).libraries.tones[0].name, original);
    press(&mut app, KeyCode::Char('y'));
    assert_eq!(song(&app).libraries.tones[0].name, format!("{original}y"));
    press(&mut app, KeyCode::Esc);
    assert_eq!(
        song(&app).libraries.tones[0].name,
        original,
        "Esc reverts the row"
    );

    // A numeric row click opens no caret: Presets have no free numeric field.
    library::show_page(&mut app, Page::Presets);
    let _buffer = draw(&mut app, 100, 30);
    click(&mut app, 50, 5);
    assert_eq!(app.library.focus, LibraryFocus::Editor);
    assert_eq!(app.library.row, 1);
    let speed = song(&app).libraries.presets[0].speed;
    press(&mut app, KeyCode::Char('9'));
    assert_eq!(song(&app).libraries.presets[0].speed, speed);
}

#[test]
fn list_actions_add_copy_reorder_rename_and_delete_an_unreferenced_item() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_page(&mut app, Page::Tones, 0);
    let before = song(&app).libraries.tones.len();

    library::action_click(&mut app, 0);
    assert_eq!(song(&app).libraries.tones.len(), before + 1);
    let added = song(&app).libraries.tones.last().unwrap().clone();
    assert_eq!(added.name, "Tone 1");
    assert_eq!(added.id, 16);
    assert_eq!(app.library.item, before);

    library::action_click(&mut app, 1);
    assert_eq!(song(&app).libraries.tones.len(), before + 2);
    let copy = song(&app).libraries.tones.last().unwrap().clone();
    assert_eq!(copy.name, "Tone 1 copy");
    assert_eq!(copy.id, 17);

    // Reordering belongs to the list: the editor keeps Ctrl+Up for its own page.
    app.library.focus = LibraryFocus::Editor;
    app.library.item = before + 1;
    press_with(&mut app, KeyCode::Up, KeyModifiers::CONTROL);
    assert_eq!(
        song(&app)
            .libraries
            .tones
            .iter()
            .skip(before)
            .map(|tone| tone.id)
            .collect::<Vec<_>>(),
        vec![16, 17],
        "Ctrl+Up outside the list reorders nothing"
    );

    app.library.focus = LibraryFocus::List;
    app.library.item = before + 1;
    press_with(&mut app, KeyCode::Up, KeyModifiers::CONTROL);
    assert_eq!(
        song(&app)
            .libraries
            .tones
            .iter()
            .skip(before)
            .map(|tone| tone.id)
            .collect::<Vec<_>>(),
        vec![17, 16],
        "reorder never changes ids"
    );

    app.library.item = before;
    press(&mut app, KeyCode::F(2));
    for character in "kit".chars() {
        press(&mut app, KeyCode::Char(character));
    }
    press(&mut app, KeyCode::Enter);
    assert!(song(&app).libraries.tones[before].name.ends_with("kit"));

    app.library.focus = LibraryFocus::List;
    press(&mut app, KeyCode::Delete);
    assert_eq!(song(&app).libraries.tones.len(), before + 1);
}

#[test]
fn deleting_a_tone_used_by_a_song_pattern_is_blocked_and_names_it() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let id = app.song.as_mut().unwrap().patterns[0].id;
    app.song.as_mut().unwrap().patterns[0].steps[0].melody.tone = Some(3);
    on_page(&mut app, Page::Tones, 3);
    press(&mut app, KeyCode::Delete);
    assert!(song(&app).libraries.tone(3).is_some());
    let error = app.library.error.clone().expect("blocked");
    assert!(error.contains("pattern"), "{error}");
    assert!(error.contains(&id.to_string()), "{error}");
}

#[test]
fn deleting_an_instrument_named_by_a_drum_digit_is_blocked_and_rhythms_are_free() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let referenced = song(&app)
        .libraries
        .drums
        .iter()
        .any(|pattern| pattern.keys().any(|key| key == 1));
    assert!(referenced, "the built-in drum patterns use key 1");
    on_page(&mut app, Page::Instruments, 0);
    press(&mut app, KeyCode::Delete);
    assert_eq!(song(&app).libraries.instruments.len(), 6);
    let error = app.library.error.clone().expect("blocked");
    assert!(error.contains("drum pattern"), "{error}");

    on_page(&mut app, Page::Rhythms, 0);
    let before = song(&app).libraries.rhythms.len();
    press(&mut app, KeyCode::Delete);
    assert_eq!(song(&app).libraries.rhythms.len(), before - 1);
}

#[test]
fn deleting_a_preset_referenced_item_names_the_preset() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    for (page, item) in [
        (Page::Chords, 0usize),
        (Page::Bass, 4usize),
        (Page::Drums, 4usize),
    ] {
        on_page(&mut app, page, item);
        let before = page.len(&song(&app).libraries);
        press(&mut app, KeyCode::Delete);
        assert_eq!(page.len(&song(&app).libraries), before, "{page:?}");
        let error = app.library.error.clone().expect("blocked");
        assert!(error.contains("preset"), "{page:?}: {error}");
    }
    // A tone a preset names is blocked too.
    let tone = song(&app).libraries.presets[0].melo_tone;
    let item = song(&app)
        .libraries
        .tones
        .iter()
        .position(|candidate| candidate.id == tone)
        .unwrap();
    on_page(&mut app, Page::Tones, item);
    press(&mut app, KeyCode::Delete);
    assert!(song(&app).libraries.tone(tone).is_some());
    assert!(app.library.error.as_deref().unwrap().contains("preset"));
}

#[test]
fn reset_library_restores_builtins_keeps_custom_items_and_keeps_references() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let builtin_name = app.builtin.tones[0].name.clone();
    app.song.as_mut().unwrap().libraries.tones[0].name = "edited".into();
    on_page(&mut app, Page::Tones, 0);
    library::action_click(&mut app, 0); // Add a custom tone at id 16.
    let custom_id = song(&app).libraries.tones.last().unwrap().id;
    assert_eq!(custom_id, 16);

    library::action_click(&mut app, 3); // Reset.
    let tones = &song(&app).libraries.tones;
    assert_eq!(tones[0].name, builtin_name, "built-in restored");
    assert!(
        tones.iter().any(|tone| tone.id == custom_id),
        "custom item kept"
    );
    assert!(
        crate::model::validation::validate_song(song(&app)).is_ok(),
        "every reference still resolves"
    );
    assert!(app.library.error.is_none());
}

#[test]
fn chords_bars_inline_edit_clamps_and_refuses_a_shrink_without_pruning() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_page(&mut app, Page::Chords, 0);
    app.library.focus = LibraryFocus::Editor;
    app.library.row = 1;

    // Shrinking progression 0 to 4 bars cuts a repeat span at 64.
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('4'));
    press(&mut app, KeyCode::Enter);
    assert_eq!(song(&app).libraries.chords[0].bars, 8);
    assert!(
        app.library.error.as_deref().unwrap().contains("repeat"),
        "{:?}",
        app.library.error
    );

    // Digits clamp to 256; growth keeps the entries and masks.
    let entries = song(&app).libraries.chords[0].entries.clone();
    press(&mut app, KeyCode::Enter);
    for digit in ['9', '9', '9'] {
        press(&mut app, KeyCode::Char(digit));
    }
    press(&mut app, KeyCode::Enter);
    assert_eq!(song(&app).libraries.chords[0].bars, 256);
    assert_eq!(song(&app).libraries.chords[0].entries, entries);
}

#[test]
fn a_long_builtin_chord_name_is_kept_whole_and_survives_the_name_row() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_page(&mut app, Page::Chords, 22);
    let name = song(&app).libraries.chords[22].name.clone();
    assert!(name.chars().count() > 15, "{name}");

    // Focusing the detail creates the shared editor; it must not shorten the value.
    app.library.focus = LibraryFocus::Editor;
    app.library.row = 0;
    press(&mut app, KeyCode::Right);
    assert_eq!(
        app.library.name_field.as_ref().map(|field| field.value()),
        Some(name.clone())
    );
    assert_eq!(song(&app).libraries.chords[22].name, name);

    // Cursor moves arrive as key outcomes but are not edits.
    press(&mut app, KeyCode::Left);
    assert_eq!(song(&app).libraries.chords[22].name, name);
    assert!(!app.dirty, "cursor moves must not dirty the song");

    // An uppercase character appends past the old 15-character limit.
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Char('A'));
    assert_eq!(
        song(&app).libraries.chords[22].name,
        format!("{name}A"),
        "uppercase input appends"
    );
    assert!(app.dirty);
}

#[test]
fn a_new_progression_clamps_zero_bars_up_to_one() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_page(&mut app, Page::Chords, 0);
    // Add appends a one-entry progression that can legally shrink.
    library::action_click(&mut app, 0);
    let index = song(&app).libraries.chords.len() - 1;
    app.library.item = index;
    app.library.focus = LibraryFocus::Editor;
    app.library.row = 1;
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Enter);
    let added = &song(&app).libraries.chords[index];
    assert_eq!(added.bars, 1);
    assert!(app.library.error.is_none(), "{:?}", app.library.error);
}

#[test]
fn drums_ctrl_c_keeps_the_name_editor_and_a_repeated_key_still_auditions() {
    let (_directory, mut app, log) = app();
    app.new_song();
    on_page(&mut app, Page::Drums, 0);
    press(&mut app, KeyCode::F(2));
    assert_eq!(app.library.row, 0);
    assert!(app.library.name_field.is_some());
    let before = song(&app).libraries.drums[0].clone();

    press_with(&mut app, KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert_eq!(
        app.library.row, 0,
        "Ctrl+C is not a grid key on the name row"
    );
    assert!(app.library.name_field.is_some());
    press(&mut app, KeyCode::Char('z'));
    assert!(song(&app).libraries.drums[0].name.ends_with('z'));
    assert_eq!(song(&app).libraries.drums[0].basic, before.basic);

    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Down);
    log.borrow_mut().clear();
    press(&mut app, KeyCode::Char('1'));
    assert!(
        log.borrow()
            .iter()
            .any(|call| matches!(call, Call::Instrument(..))),
        "a matching hex key auditions"
    );
    press(&mut app, KeyCode::Left);
    log.borrow_mut().clear();
    press(&mut app, KeyCode::Char('1'));
    assert!(
        log.borrow()
            .iter()
            .any(|call| matches!(call, Call::Instrument(..))),
        "re-pressing the key already in the cell still auditions"
    );
}

#[test]
fn every_library_page_keeps_the_one_strip_and_status_line() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    library::show_page(&mut app, Page::Drums);
    let buffer = draw(&mut app, 120, 30);
    for row in [26u16, 27, 28] {
        assert_eq!(
            row_text(&buffer, row).chars().filter(|c| *c == '<').count(),
            2,
            "row {row}"
        );
    }
    assert!(row_text(&buffer, 0).contains("8bit BGM rat"));
    assert!(row_text(&buffer, 29).contains("octave"));
}

#[test]
fn a_template_with_no_rhythm_onset_is_refused_on_save() {
    let (directory, mut app, _log) = app();
    app.new_song();
    for rhythm in &mut app.song.as_mut().unwrap().libraries.rhythms {
        rhythm.steps[0] = crate::model::rhythm::RhythmCell::Hold;
    }
    assert!(!app.save_to("Bad", None));
    assert!(
        app.status_message().unwrap().contains("onset"),
        "{:?}",
        app.status_message()
    );
    assert!(!crate::storage::song_path(directory.path(), "Bad").exists());
}

#[test]
fn presets_apply_fills_the_generator_form_without_generating_or_touching_meter_and_step() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_page(&mut app, Page::Presets, 0);
    let preset = song(&app).libraries.presets[0].clone();
    let before = app.song.clone();
    let undo = app.undo.len();
    let dirty = app.is_dirty();
    library::action_click(&mut app, 3);
    let form = &app.generator.as_ref().expect("the form opened").form;
    assert_eq!(form.generator.speed, preset.speed);
    assert_eq!(form.generator.chord, preset.chord);
    assert_eq!(form.generator.bass, preset.bass);
    assert_eq!(form.generator.drums, preset.drums);
    assert_eq!(form.generator.melo_tone, preset.melo_tone);
    assert_eq!(form.generator.layout, preset.layout);
    assert_eq!(form.generator.meter, crate::model::step::Meter::COMMON);
    assert_eq!(form.generator.step, 16);
    assert_eq!(app.song, before, "no generation and no song edit");
    assert_eq!(app.is_dirty(), dirty);
    assert_eq!(app.undo.len(), undo);
    assert!(app.generator.as_ref().unwrap().error.is_none());
}

#[test]
fn instrument_keys_are_uppercase_hex_and_a_referenced_key_cannot_change() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_page(&mut app, Page::Instruments, 0);
    app.library.focus = LibraryFocus::Editor;
    app.library.row = 0;
    let before = song(&app).libraries.instruments[0].key;
    press(&mut app, KeyCode::Left);
    assert_eq!(song(&app).libraries.instruments[0].key, before);
    assert!(
        app.library
            .error
            .as_deref()
            .unwrap()
            .contains("drum pattern"),
        "{:?}",
        app.library.error
    );

    library::action_click(&mut app, 0); // A custom instrument takes the smallest free key.
    let index = song(&app).libraries.instruments.len() - 1;
    assert_eq!(app.library.item, index);
    let key = song(&app).libraries.instruments[index].key;
    assert_eq!(key, 4);
    app.library.row = 0;
    press(&mut app, KeyCode::Right);
    let next = song(&app).libraries.instruments[index].key;
    assert!(next > 4 && next <= 15, "{next}");
    press(&mut app, KeyCode::Char('a'));
    assert_eq!(song(&app).libraries.instruments[index].key, 10);
    let buffer = draw(&mut app, 100, 30);
    let content: String = (2u16..26).map(|y| row_text(&buffer, y)).collect();
    assert!(content.contains("A DR"), "uppercase hex key: {content}");
}

#[test]
fn list_focus_a_adds_an_item_and_insert_is_inert() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_page(&mut app, Page::Tones, 0);
    let before = song(&app).libraries.tones.len();

    press(&mut app, KeyCode::Insert);
    assert_eq!(
        song(&app).libraries.tones.len(),
        before,
        "Insert adds nothing"
    );
    assert_eq!(app.library.item, 0, "Insert leaves the selection alone");

    press(&mut app, KeyCode::Char('a'));
    assert_eq!(
        song(&app).libraries.tones.len(),
        before + 1,
        "a appends an item"
    );
    assert_eq!(app.library.item, before, "the new item is selected");

    press(&mut app, KeyCode::Char('A'));
    assert_eq!(
        song(&app).libraries.tones.len(),
        before + 2,
        "A appends another item"
    );
    assert_eq!(
        app.library.item,
        before + 1,
        "the second new item is selected"
    );
}

#[test]
fn chords_entries_a_adds_an_entry_not_a_progression_and_insert_is_inert() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_page(&mut app, Page::Chords, 0);
    app.library.focus = LibraryFocus::Editor;
    app.library.row = 2;
    app.library.entry = 0;
    app.library.column = 0;
    // A one-entry progression with free bar boundaries for the add to land in.
    {
        let chord = &mut app.song.as_mut().unwrap().libraries.chords[0];
        chord.bars = 4;
        chord.entries = vec![ChordEntry::notes(
            0,
            ChordMask::parse("210000000000").unwrap(),
            None,
        )];
    }
    let progressions_before = song(&app).libraries.chords.len();
    let locs_before: Vec<u16> = song(&app).libraries.chords[0]
        .entries
        .iter()
        .map(|entry| entry.loc)
        .collect();

    press(&mut app, KeyCode::Insert);
    let locs_after_insert: Vec<u16> = song(&app).libraries.chords[0]
        .entries
        .iter()
        .map(|entry| entry.loc)
        .collect();
    assert_eq!(locs_after_insert, locs_before, "Insert adds no entry");

    press(&mut app, KeyCode::Char('a'));
    let chord = &song(&app).libraries.chords[0];
    assert_eq!(
        song(&app).libraries.chords.len(),
        progressions_before,
        "a adds an entry, not a progression"
    );
    assert_eq!(chord.entries.len(), locs_before.len() + 1);
    let locs_after: Vec<u16> = chord.entries.iter().map(|entry| entry.loc).collect();
    let mut sorted = locs_after.clone();
    sorted.sort_unstable();
    assert_eq!(locs_after, sorted, "entries stay sorted by loc");
    for loc in &locs_before {
        assert!(locs_after.contains(loc), "existing entry at {loc} kept");
    }
    let inserted = &chord.entries[app.library.entry];
    assert_eq!(inserted.loc % 16, 0, "new entry sits on a bar boundary");
    assert!(inserted.repeat.is_none(), "new entry holds its own notes");
    assert!(!locs_before.contains(&inserted.loc), "new loc is free");

    press(&mut app, KeyCode::Char('A'));
    let chord = &song(&app).libraries.chords[0];
    assert_eq!(
        song(&app).libraries.chords.len(),
        progressions_before,
        "A adds an entry, not a progression"
    );
    assert_eq!(chord.entries.len(), locs_before.len() + 2);
    let locs_after_a: Vec<u16> = chord.entries.iter().map(|entry| entry.loc).collect();
    let mut sorted = locs_after_a.clone();
    sorted.sort_unstable();
    assert_eq!(locs_after_a, sorted, "entries stay sorted by loc after A");
    let inserted_a = &chord.entries[app.library.entry];
    assert!(!locs_after.contains(&inserted_a.loc), "A's new loc is free");
}

#[test]
fn instruments_sweep_plus_duplicates_the_pitch_and_insert_is_inert() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_page(&mut app, Page::Instruments, 0);
    app.library.focus = LibraryFocus::Editor;
    app.library.row = 4;
    app.library.column = 0;
    let notes_before = song(&app).libraries.instruments[0].notes.clone();

    press(&mut app, KeyCode::Insert);
    assert_eq!(
        song(&app).libraries.instruments[0].notes,
        notes_before,
        "Insert duplicates nothing"
    );
    assert_eq!(app.library.column, 0);

    press(&mut app, KeyCode::Char('+'));
    let notes_after = &song(&app).libraries.instruments[0].notes;
    assert_eq!(
        notes_after.len(),
        notes_before.len() + 1,
        "length grows by one"
    );
    assert_eq!(app.library.column, 1, "cursor moves onto the copy");
    assert_eq!(notes_after[0], notes_before[0]);
    assert_eq!(
        notes_after[1], notes_before[0],
        "copied pitch follows the cursor"
    );
    assert_eq!(
        notes_after[2..],
        notes_before[1..],
        "the remaining pitches keep their order"
    );
    assert!(app.library.error.is_none(), "{:?}", app.library.error);

    // A `+` arriving with SHIFT (as on many layouts) duplicates too.
    press_with(&mut app, KeyCode::Char('+'), KeyModifiers::SHIFT);
    let notes_after_shift = &song(&app).libraries.instruments[0].notes;
    assert_eq!(
        notes_after_shift.len(),
        notes_before.len() + 2,
        "SHIFT-+ grows the sweep by one more"
    );
    assert_eq!(app.library.column, 2, "cursor moves onto the second copy");
    assert_eq!(
        notes_after_shift[2], notes_after_shift[1],
        "the second copy duplicates the pitch under the cursor"
    );
    assert!(app.library.error.is_none(), "{:?}", app.library.error);

    // The key row still reads hex digits: a and d are keys, not add-keys.
    library::action_click(&mut app, 0);
    let index = song(&app).libraries.instruments.len() - 1;
    app.library.focus = LibraryFocus::Editor;
    app.library.row = 0;
    press(&mut app, KeyCode::Char('a'));
    assert_eq!(
        song(&app).libraries.instruments[index].key,
        10,
        "a is hex A"
    );
    press(&mut app, KeyCode::Char('d'));
    assert_eq!(
        song(&app).libraries.instruments[index].key,
        13,
        "d is hex D"
    );
}
