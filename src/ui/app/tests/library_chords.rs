//! The Library Chords list prefixes each progression with its stable id, the
//! number the Generator's chord fields show for that progression.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, form, open_song_target, press, press_with};
use crate::model::chord::{Chord, ChordEntry};
use crate::model::song::Song;
use crate::ui::generator::Row;
use crate::ui::library::{self, LibraryFocus, Page};
use crate::ui::screen::Tab;
use crate::ui::test_support::{draw, row_text};

fn mask(text: &str) -> crate::model::chord::ChordMask {
    crate::model::chord::ChordMask::parse(text).unwrap()
}

fn on_chords(app: &mut crate::ui::App, item: usize) {
    app.set_tab(Tab::Library);
    library::show_page(app, Page::Chords);
    app.library.item = item;
    app.library.focus = LibraryFocus::List;
    app.library.error = None;
}

fn song(app: &crate::ui::App) -> &Song {
    app.song.as_ref().expect("song")
}

/// The list label for one progression: the id aligned to two columns, a space,
/// then the name (`0  Name`, `10 Name`).
fn label(id: u32, name: &str) -> String {
    format!("{:<2} {}", id, name)
}

fn screen_text(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 180, 45);
    (0..45)
        .map(|y| row_text(&buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

fn pairs(app: &crate::ui::App) -> Vec<(u32, String)> {
    song(app)
        .libraries
        .chords
        .iter()
        .map(|chord| (chord.id, chord.name.clone()))
        .collect()
}

fn locked_on_chords(app: &mut crate::ui::App, item: usize) {
    app.new_song();
    app.new_empty_pattern();
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    on_chords(app, item);
}

fn chords(app: &crate::ui::App) -> Vec<Chord> {
    song(app).libraries.chords.clone()
}

fn assert_refused(app: &crate::ui::App, before: &[Chord]) {
    assert_eq!(
        chords(app).as_slice(),
        before,
        "refusal leaves progressions (content and order) unchanged"
    );
    let error = app
        .library
        .error
        .as_deref()
        .expect("refusal shows the lock message in the inline error field");
    assert!(
        error.contains("clear the pattern pool first"),
        "lock message tells the user to clear the pool: {error}"
    );
    assert!(!app.is_dirty(), "refusal does not mark the song dirty");
    assert!(app.undo.is_empty(), "refusal pushes no undo snapshot");
}

fn list_focus(app: &mut crate::ui::App, item: usize) {
    on_chords(app, item);
    app.library.name_field = None;
}

fn give_first_entry_a_base(app: &mut crate::ui::App) {
    app.song.as_mut().unwrap().libraries.chords[0].entries[0].base = Some(0);
}

fn actions_focus(app: &mut crate::ui::App, action: usize) {
    app.library.focus = LibraryFocus::Actions;
    app.library.action = action;
    app.library.error = None;
}

fn editor_focus(app: &mut crate::ui::App, row: usize, entry: usize, column: usize) {
    app.library.focus = LibraryFocus::Editor;
    app.library.row = row;
    app.library.entry = entry;
    app.library.column = column;
    app.library.error = None;
    app.library.name_field = None;
    app.library.bars_draft = None;
    app.library.loc_draft = None;
    app.library.snapshot_taken = false;
}

#[test]
fn chords_list_shows_stable_ids_that_survive_reorder_and_match_the_generator() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_chords(&mut app, 0);

    let before = pairs(&app);
    assert!(before.len() > 10, "built-ins include a multi-digit id");
    let multi = before
        .iter()
        .find(|(id, _name)| *id >= 10)
        .expect("a multi-digit id")
        .clone();

    // The rendered list carries each row's own id, aligned across widths.
    let screen = screen_text(&mut app);
    for (id, name) in &before[..2] {
        assert!(
            screen.contains(&label(*id, name)),
            "list shows id {id} for {name:?}"
        );
    }
    assert!(
        screen.contains(&label(multi.0, &multi.1)),
        "multi-digit id aligns in the list: {} {}",
        multi.0,
        multi.1
    );
    let first_at = screen
        .find(&label(before[0].0, &before[0].1))
        .expect("first row rendered");
    let second_at = screen
        .find(&label(before[1].0, &before[1].1))
        .expect("second row rendered");
    assert!(first_at < second_at, "list order before reorder");

    // Moving the second progression to the top keeps its id attached to its
    // name: reordering renumbers nothing.
    app.library.item = 1;
    app.library.focus = LibraryFocus::List;
    press_with(&mut app, KeyCode::Up, KeyModifiers::CONTROL);
    let after = pairs(&app);
    assert_eq!(after[0], before[1]);
    assert_eq!(after[1], before[0]);
    let mut sorted_before = before.clone();
    sorted_before.sort();
    let mut sorted_after = after.clone();
    sorted_after.sort();
    assert_eq!(sorted_before, sorted_after);

    // The moved row now leads the rendered list under its own id.
    let screen = screen_text(&mut app);
    let now_first = screen
        .find(&label(after[0].0, &after[0].1))
        .expect("reordered first row rendered");
    let now_second = screen
        .find(&label(after[1].0, &after[1].1))
        .expect("reordered second row rendered");
    assert!(
        now_first < now_second,
        "moved progression leads the list with its own id"
    );

    // The Generator's chord field shows that same stable id.
    let (id, name) = after[0].clone();
    open_song_target(&mut app);
    form(&mut app).chord = id;
    let state = app.generator.as_ref().expect("overlay open");
    let chord_at = state
        .rows()
        .iter()
        .position(|row| *row == Row::Chord)
        .expect("chord field row visible on the song form");
    let library = &app.song.as_ref().expect("song").libraries;
    let values = state.values(library);
    assert_eq!(values[chord_at], format!("{id} {name}"));
    assert!(
        screen.contains(&label(id, &name)),
        "generator id {id} is the list prefix for {name:?}"
    );
}

#[test]
fn progression_add_copy_delete_and_reorder_are_refused_while_patterns_exist() {
    let (_directory, mut app, _log) = app();
    locked_on_chords(&mut app, 0);
    let before = chords(&app);

    // Add: list key, action-bar keys and the mouse action route.
    list_focus(&mut app, 0);
    press(&mut app, KeyCode::Char('a'));
    assert_refused(&app, &before);
    list_focus(&mut app, 0);
    press(&mut app, KeyCode::Char('A'));
    assert_refused(&app, &before);
    actions_focus(&mut app, 0);
    press(&mut app, KeyCode::Enter);
    assert_refused(&app, &before);
    actions_focus(&mut app, 0);
    library::action_click(&mut app, 0);
    assert_refused(&app, &before);

    // Copy: action-bar keys and the mouse action route.
    actions_focus(&mut app, 1);
    press(&mut app, KeyCode::Enter);
    assert_refused(&app, &before);
    actions_focus(&mut app, 0);
    library::action_click(&mut app, 1);
    assert_refused(&app, &before);

    // Delete: list key, action-bar keys and the generic mouse delete route.
    // The lock message wins even for progression 0, which the reference
    // guards also protect.
    list_focus(&mut app, 0);
    press(&mut app, KeyCode::Delete);
    assert_refused(&app, &before);
    actions_focus(&mut app, 2);
    press(&mut app, KeyCode::Enter);
    assert_refused(&app, &before);
    actions_focus(&mut app, 0);
    library::action_click(&mut app, 2);
    assert_refused(&app, &before);

    // Reorder: Ctrl+Up / Ctrl+Down from the list.
    list_focus(&mut app, 1);
    press_with(&mut app, KeyCode::Up, KeyModifiers::CONTROL);
    assert_refused(&app, &before);
    list_focus(&mut app, 0);
    press_with(&mut app, KeyCode::Down, KeyModifiers::CONTROL);
    assert_refused(&app, &before);
}

#[test]
fn renaming_a_progression_is_refused_while_patterns_exist_through_every_route() {
    let (_directory, mut app, _log) = app();
    locked_on_chords(&mut app, 0);
    let before = chords(&app);
    let original = before[0].name.clone();

    // List F2 opens the name editor (browsing); typing into it is refused.
    list_focus(&mut app, 0);
    press(&mut app, KeyCode::F(2));
    assert_eq!(app.library.focus, LibraryFocus::Editor);
    assert_eq!(app.library.row, 0);
    press(&mut app, KeyCode::Char('x'));
    assert_refused(&app, &before);
    assert_eq!(
        app.library.name_field.as_ref().map(|field| field.value()),
        Some(original.clone()),
        "the refused keystroke does not enter the name editor"
    );
    press(&mut app, KeyCode::Char('y'));
    assert_refused(&app, &before);
    press(&mut app, KeyCode::Enter);

    // Direct editor typing on the name row, including Backspace.
    editor_focus(&mut app, 0, 0, 0);
    press(&mut app, KeyCode::Char('z'));
    assert_refused(&app, &before);
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Backspace);
    assert_refused(&app, &before);
    press(&mut app, KeyCode::Enter);

    // A form-row click focuses the name row; typing there is refused too.
    editor_focus(&mut app, 1, 0, 0);
    library::field_click(&mut app, 0);
    assert_eq!(app.library.focus, LibraryFocus::Editor);
    assert_eq!(app.library.row, 0);
    press(&mut app, KeyCode::Char('q'));
    assert_refused(&app, &before);
    press(&mut app, KeyCode::Esc);
    assert_refused(&app, &before);
}

#[test]
fn progression_editor_edits_are_refused_while_patterns_exist() {
    let (_directory, mut app, _log) = app();
    locked_on_chords(&mut app, 0);
    // Give entry 0 an explicit base so a mask edit that would change the
    // derived base is covered by the unchanged comparison.
    give_first_entry_a_base(&mut app);
    let before = chords(&app);

    // Bars: start a draft, type, commit.
    editor_focus(&mut app, 1, 0, 0);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('4'));
    press(&mut app, KeyCode::Enter);
    assert_refused(&app, &before);
    assert_eq!(
        app.library.bars_draft, None,
        "refused bars commit drops the draft"
    );

    // Entry add and delete.
    editor_focus(&mut app, 2, 0, 0);
    press(&mut app, KeyCode::Char('a'));
    assert_refused(&app, &before);
    press(&mut app, KeyCode::Delete);
    assert_refused(&app, &before);

    // Entry kind toggle (entry 1 holds its own notes).
    editor_focus(&mut app, 2, 1, 1);
    press(&mut app, KeyCode::Enter);
    assert_refused(&app, &before);

    // Repeat-target changes on entry 4 (a repeat of entry 0).
    editor_focus(&mut app, 2, 4, 1);
    press(&mut app, KeyCode::Right);
    assert_refused(&app, &before);
    press(&mut app, KeyCode::Left);
    assert_refused(&app, &before);

    // Entry step changes: type a step draft and commit it, via both the
    // Enter-started draft and the Backspace-started draft.
    editor_focus(&mut app, 2, 2, 0);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('8'));
    press(&mut app, KeyCode::Enter);
    assert_refused(&app, &before);
    assert_eq!(
        app.library.loc_draft, None,
        "refused step commit drops the draft"
    );
    editor_focus(&mut app, 2, 2, 0);
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Char('8'));
    press(&mut app, KeyCode::Enter);
    assert_refused(&app, &before);

    // Mask edits by keyboard: Space cycles a role, a digit sets one and
    // Backspace clears one. Column 2 is entry 0's first cell (its root);
    // cycling it away would also change the explicit base set above.
    editor_focus(&mut app, 2, 0, 2);
    press(&mut app, KeyCode::Char(' '));
    assert_refused(&app, &before);
    press(&mut app, KeyCode::Char('3'));
    assert_refused(&app, &before);
    press(&mut app, KeyCode::Backspace);
    assert_refused(&app, &before);
}

#[test]
fn a_mouse_mask_click_is_refused_while_patterns_exist() {
    let (_directory, mut app, _log) = app();
    locked_on_chords(&mut app, 0);
    give_first_entry_a_base(&mut app);
    let before = chords(&app);

    editor_focus(&mut app, 2, 0, 0);
    // The mouse cell route: LibraryCell dispatch lands in cell_click.
    library::cell_click(&mut app, 2, 2);
    assert_refused(&app, &before);
    assert_eq!(app.library.row, 2);
    assert_eq!(app.library.column, 2);
    library::cell_click(&mut app, 2, 5);
    assert_refused(&app, &before);
}

#[test]
fn browsing_chords_and_other_library_pages_still_work_while_patterns_exist() {
    let (_directory, mut app, _log) = app();
    locked_on_chords(&mut app, 0);
    let before = chords(&app);

    // Selection still moves.
    list_focus(&mut app, 0);
    press(&mut app, KeyCode::Down);
    assert_eq!(app.library.item, 1);
    press(&mut app, KeyCode::Up);
    assert_eq!(app.library.item, 0);

    // Opening the editor view from the list still works.
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.library.focus, LibraryFocus::Editor);

    // Selecting an entry row by mouse still works.
    library::entry_click(&mut app, 3);
    assert_eq!(app.library.focus, LibraryFocus::Editor);
    assert_eq!(app.library.row, 2);
    assert_eq!(app.library.entry, 3);

    // Sub-tab switching still works by keyboard and by click.
    press(&mut app, KeyCode::Char('}'));
    assert_eq!(app.library.page, Page::Bass);
    library::subtab_click(&mut app, 1);
    assert_eq!(app.library.page, Page::Chords);
    library::show_page(&mut app, Page::Drums);
    assert_eq!(app.library.page, Page::Drums);
    library::show_page(&mut app, Page::Chords);
    assert_eq!(app.library.page, Page::Chords);
    let screen = screen_text(&mut app);
    assert!(
        screen.contains("entries"),
        "chords editor renders: {screen}"
    );

    // Previews on Bass, Drums and Rhythms are unaffected by the lock.
    let rhythm_item = song(&app)
        .libraries
        .rhythms
        .iter()
        .position(|rhythm| rhythm.starts_with_onset())
        .expect("a rhythm with an onset");
    for (page, item) in [
        (Page::Bass, 4usize),
        (Page::Drums, 4usize),
        (Page::Rhythms, rhythm_item),
    ] {
        library::show_page(&mut app, page);
        app.library.item = item;
        app.library.focus = LibraryFocus::Editor;
        app.library.row = 1;
        app.library.error = None;
        press(&mut app, KeyCode::Char('p'));
        assert!(
            app.preview.is_some(),
            "{page:?} preview still starts while patterns exist"
        );
        assert_eq!(chords(&app).as_slice(), before.as_slice());
    }
    library::show_page(&mut app, Page::Chords);
    assert!(app.preview.is_none(), "leaving the page stops the preview");

    // Other Library pages remain fully editable: adding a tone works.
    library::show_page(&mut app, Page::Tones);
    let tones_before = song(&app).libraries.tones.len();
    library::action_click(&mut app, 0);
    assert_eq!(song(&app).libraries.tones.len(), tones_before + 1);
    assert_eq!(chords(&app).as_slice(), before.as_slice());
}

#[test]
fn chord_editing_works_as_today_when_the_pattern_pool_is_empty() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_chords(&mut app, 0);
    let ids = |app: &crate::ui::App| {
        song(app)
            .libraries
            .chords
            .iter()
            .map(|chord| chord.id)
            .collect::<Vec<_>>()
    };

    // The existing reference guard still refuses deleting progression 0.
    let len = chords(&app).len();
    list_focus(&mut app, 0);
    press(&mut app, KeyCode::Delete);
    assert_eq!(chords(&app).len(), len);
    let error = app.library.error.clone().expect("reference guard message");
    assert!(error.contains("preset"), "{error}");
    assert!(!app.is_dirty());
    assert!(app.undo.is_empty());

    // Reorder still works.
    let before_ids = ids(&app);
    list_focus(&mut app, 1);
    press_with(&mut app, KeyCode::Up, KeyModifiers::CONTROL);
    let after_ids = ids(&app);
    assert_eq!(after_ids[0], before_ids[1]);
    assert_eq!(after_ids[1], before_ids[0]);

    // Add and copy still work, through the list key and the action bar.
    list_focus(&mut app, 0);
    press(&mut app, KeyCode::Char('a'));
    assert_eq!(chords(&app).len(), len + 1);
    library::action_click(&mut app, 1);
    assert_eq!(chords(&app).len(), len + 2);

    // Renaming through F2 still works.
    let index = chords(&app).len() - 1;
    list_focus(&mut app, index);
    press(&mut app, KeyCode::F(2));
    press(&mut app, KeyCode::Char('Z'));
    press(&mut app, KeyCode::Enter);
    assert!(chords(&app)[index].name.ends_with('Z'));

    // Deleting the unreferenced copy still works.
    list_focus(&mut app, index);
    press(&mut app, KeyCode::Delete);
    assert_eq!(chords(&app).len(), len + 1);
}

#[test]
fn progression_editor_edits_work_as_today_when_the_pattern_pool_is_empty() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_chords(&mut app, 0);

    // Mask edit: Space on entry 0's root cell clears the root role.
    editor_focus(&mut app, 2, 0, 2);
    press(&mut app, KeyCode::Char(' '));
    let mask = chords(&app)[0].entries[0]
        .notes
        .expect("entry 0 holds notes");
    assert!(mask.as_string().starts_with('0'), "{}", mask.as_string());

    // Kind toggle: entry 1 becomes a repeat of entry 0.
    editor_focus(&mut app, 2, 1, 1);
    press(&mut app, KeyCode::Enter);
    assert_eq!(chords(&app)[0].entries[1].repeat, Some(0));

    // Repeat target: entry 4 repeats entry 1 after Right on the kind column.
    editor_focus(&mut app, 2, 4, 1);
    press(&mut app, KeyCode::Right);
    assert_eq!(chords(&app)[0].entries[4].repeat, Some(1));

    // Step change: the last entry moves from step 120 to 124.
    editor_focus(&mut app, 2, 8, 0);
    press(&mut app, KeyCode::Enter);
    for digit in ['1', '2', '4'] {
        press(&mut app, KeyCode::Char(digit));
    }
    press(&mut app, KeyCode::Enter);
    assert_eq!(chords(&app)[0].entries[8].loc, 124);

    // Bars commit: growing progression 0 to 9 bars.
    editor_focus(&mut app, 1, 0, 0);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('9'));
    press(&mut app, KeyCode::Enter);
    assert_eq!(chords(&app)[0].bars, 9);
    assert!(app.is_dirty());
    assert!(!app.undo.is_empty());
}

#[test]
fn entry_add_and_delete_work_as_today_when_the_pattern_pool_is_empty() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_chords(&mut app, 0);
    // A one-entry progression with free bar boundaries, as in library.rs.
    {
        let chord = &mut app.song.as_mut().unwrap().libraries.chords[0];
        chord.bars = 4;
        chord.entries = vec![crate::model::chord::ChordEntry::notes(
            0,
            crate::model::chord::ChordMask::parse("210000000000").expect("mask"),
            None,
        )];
    }
    editor_focus(&mut app, 2, 0, 0);
    press(&mut app, KeyCode::Char('a'));
    assert_eq!(chords(&app)[0].entries.len(), 2);
    press(&mut app, KeyCode::Delete);
    assert_eq!(chords(&app)[0].entries.len(), 1);
}
#[test]
fn entry_rows_and_the_mask_header_render_the_shared_chord_symbols() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    // One progression of representative qualities: C major, F major, A minor,
    // Dm7 and Fmaj7, each on its own whole-bar entry.
    let qualities: [(&str, &str); 5] = [
        ("209019030909", "C"),
        ("309092090109", "F"),
        ("109039090209", "Am"),
        ("102001000309", "Dm7"),
        ("309012090109", "Fmaj7"),
    ];
    {
        let chord = &mut app.song.as_mut().unwrap().libraries.chords[0];
        chord.bars = 5;
        chord.entries = qualities
            .iter()
            .enumerate()
            .map(|(index, (mask_text, _))| {
                crate::model::chord::ChordEntry::notes((index * 16) as u16, mask(mask_text), None)
            })
            .collect();
    }
    on_chords(&mut app, 0);
    editor_focus(&mut app, 2, 0, 0);
    let screen = screen_text(&mut app);
    for (mask_text, symbol) in qualities {
        assert!(
            screen.contains(&format!("{mask_text} {symbol}")),
            "entry row shows the mask with symbol {symbol}: {screen}"
        );
    }
    // The symbol follows the mask directly: no Roman-numeral prefix on any entry
    // row (the built-in progression names on the left still keep theirs).
    assert!(screen.contains("209019030909 C"), "{screen}");
    assert!(!screen.contains("209019030909 209019030909 "), "{screen}");
    let symbol_rows: Vec<String> = qualities
        .iter()
        .map(|(mask_text, symbol)| format!("{mask_text} {symbol} "))
        .collect();
    for row in screen.lines().filter(|row| row.contains("  notes  ")) {
        assert!(
            symbol_rows.iter().any(|sym| row.contains(sym.as_str())),
            "entry row shows mask + symbol only, no Roman numeral: {row}"
        );
    }

    // The mask strip header for the selected entry carries the same symbol.
    editor_focus(&mut app, 2, 3, 2);
    let screen = screen_text(&mut app);
    assert!(
        screen.contains("mask 102001000309  Dm7"),
        "the mask header shows the shared symbol: {screen}"
    );
}

#[test]
fn repeat_missing_and_invalid_entries_keep_their_display() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    {
        let chord = &mut app.song.as_mut().unwrap().libraries.chords[0];
        chord.bars = 2;
        chord.entries = vec![
            crate::model::chord::ChordEntry::notes(
                0,
                crate::model::chord::ChordMask::parse("209019030909").unwrap(),
                None,
            ),
            ChordEntry::repeat(16, 0),
        ];
    }
    on_chords(&mut app, 0);
    editor_focus(&mut app, 2, 0, 0);
    let screen = screen_text(&mut app);
    assert!(screen.contains("1.0   notes  209019030909 C"), "{screen}");
    assert!(screen.contains("2.0  repeat  repeat -> 1.0"), "{screen}");

    // A None-mask entry row reads `invalid`, unchanged by the symbol switch.
    let chord = &mut app.song.as_mut().unwrap().libraries.chords[0];
    chord.entries[0].notes = None;
    on_chords(&mut app, 0);
    editor_focus(&mut app, 2, 0, 0);
    let screen = screen_text(&mut app);
    assert!(screen.contains("1.0   notes  invalid"), "{screen}");
}
