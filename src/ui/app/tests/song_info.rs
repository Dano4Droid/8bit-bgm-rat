//! Pattern provenance info popup: open/close keys, mouse button, generated
//! provenance lines, stored entries, regen rows, and span symbols.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::song_info_support::{
    edit_song, find_text, line_after_progression, mask, page_text, popup_text, set_origin_entries,
    set_pattern_spans, set_progression_entries,
};
use super::{app, click, generated, press, press_with, seed_song};
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;
use crate::ui::test_support::draw;

#[test]
fn i_opens_the_info_popup_and_esc_enter_or_i_closes_it_without_editing() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    app.dirty = false;
    app.tab = Tab::Song;
    let patterns = app.song.as_ref().unwrap().patterns.len();
    let undo = app.undo.len();

    press(&mut app, KeyCode::Char('i'));
    assert!(app.song_info, "i opens the popup on the pool");
    assert!(!app.is_dirty());
    assert_eq!(app.undo.len(), undo);

    // Every other key is swallowed: no new pattern, no delete prompt, no play range edit.
    press(&mut app, KeyCode::Char('n'));
    press(&mut app, KeyCode::Delete);
    press_with(
        &mut app,
        KeyCode::Backspace,
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    assert!(app.dialog.is_none(), "the page never sees Delete");
    assert_eq!(app.song.as_ref().unwrap().patterns.len(), patterns);
    assert!(!app.is_dirty());

    press(&mut app, KeyCode::Esc);
    assert!(!app.song_info);
    press(&mut app, KeyCode::Char('I'));
    assert!(app.song_info);
    press(&mut app, KeyCode::Enter);
    assert!(!app.song_info);
    press(&mut app, KeyCode::Char('i'));
    assert!(app.song_info);
    press(&mut app, KeyCode::Char('i'));
    assert!(!app.song_info);
    assert_eq!(app.undo.len(), undo, "no undo snapshot was pushed");
    assert!(!app.is_dirty());
}

#[test]
fn i_opens_only_while_the_pool_has_focus() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Arrangement;
    press(&mut app, KeyCode::Char('i'));
    assert!(!app.song_info, "the arrangement pane has no info popup");
    app.song_focus = SongPane::Pool;
    press(&mut app, KeyCode::Char('i'));
    assert!(app.song_info);
}

#[test]
fn the_info_button_opens_the_popup_through_the_mouse() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    app.tab = Tab::Song;
    let buffer = draw(&mut app, 100, 30);
    let (x, y) = find_text(&buffer, "Info").expect("the pool action bar carries Info");
    click(&mut app, x, y);
    assert!(app.song_info);
    press(&mut app, KeyCode::Enter);
    assert!(!app.song_info);
}

#[test]
fn the_popup_shows_the_seed_and_progression_for_a_generated_pattern() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    app.tab = Tab::Song;
    let song = app.song.as_ref().unwrap();
    let origin = song.patterns[0].origin.as_ref().expect("generated origin");
    let seed = origin.seed;
    let chord = origin.params.chord;
    let name = song.libraries.chord(chord).unwrap().name.clone();
    let label = song.patterns[0].name.clone();
    let preset_line = format!(
        "preset {}",
        origin
            .params
            .preset
            .and_then(|id| song.libraries.preset(id))
            .map_or("-", |preset| preset.name.as_str())
    );

    press(&mut app, KeyCode::Char('i'));
    let buffer = draw(&mut app, 100, 30);
    let text = page_text(&buffer);
    assert!(text.contains(&format!("Pattern 01 · {label}")), "{text}");
    assert!(text.contains(&format!("seed {seed}")), "{text}");
    assert!(text.contains(&format!("progression {name}")), "{text}");
    assert!(text.contains(&preset_line), "{text}");
}

#[test]
fn the_popup_shows_the_hand_made_message_and_the_chord_spans() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    edit_song(&mut app, |song| {
        song.patterns[0].chord_spans = vec![
            crate::model::chord::ChordSpan::new(
                0,
                crate::model::chord::ChordMask::parse("209019030909").unwrap(),
            ),
            crate::model::chord::ChordSpan {
                loc: 8,
                notes: crate::model::chord::ChordMask::parse("901093090920").unwrap(),
                base: Some(2),
            },
        ];
    });
    app.tab = Tab::Song;
    press(&mut app, KeyCode::Char('i'));
    let text = page_text(&draw(&mut app, 100, 30));
    assert!(
        text.contains("hand-made pattern - no generator settings"),
        "{text}"
    );
    assert!(text.contains("chord step 0  C  base -"), "{text}");
    assert!(text.contains("chord step 8  D  base 2"), "{text}");
    assert!(!text.contains("regen row"), "no row marker: {text}");
    assert!(!text.contains("entry unknown"), "no entry line: {text}");
    assert!(!text.contains("entries "), "no entry line: {text}");
    assert!(!text.contains("inferred"), "no entry line: {text}");
}

#[test]
fn the_popup_shows_the_single_stored_entry_after_the_progression_line() {
    use crate::model::chord::{ChordEntry, ChordSpan};

    let (_directory, mut app, _log) = app();
    generated(&mut app);
    set_origin_entries(&mut app, vec![0]);
    app.dirty = false;
    let undo = app.undo.len();

    let text = popup_text(&mut app);
    let entry_line = line_after_progression(&text);
    assert!(entry_line.contains("entry 1"), "stored entry: {entry_line}");
    assert!(!entry_line.contains("entries"), "singular: {entry_line}");
    assert!(!entry_line.contains('('), "no suffix: {entry_line}");
    assert!(!text.contains("inferred"), "never inferred: {text}");
    assert!(!app.is_dirty(), "the popup stays read-only");
    assert_eq!(app.undo.len(), undo, "the popup pushes no undo");

    // The stored entry wins even when the spans would uniquely match a
    // different entry: nothing is inferred from them any more.
    set_progression_entries(
        &mut app,
        vec![
            ChordEntry::notes(0, mask("209019030909"), None),
            ChordEntry::notes(4, mask("901093090920"), Some(3)),
            ChordEntry::notes(8, mask("200000000000"), None),
        ],
    );
    set_pattern_spans(
        &mut app,
        vec![ChordSpan {
            loc: 0,
            notes: mask("901093090920"),
            base: Some(3),
        }],
    );
    let text = popup_text(&mut app);
    let entry_line = line_after_progression(&text);
    assert!(
        entry_line.contains("entry 1"),
        "stored entry, not the span match: {entry_line}"
    );
    assert!(!text.contains("entry 2"), "no inferred entry: {text}");
    assert!(!text.contains("inferred"), "never inferred: {text}");
}

#[test]
fn the_popup_shows_several_stored_entries_in_ascending_order() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    set_origin_entries(&mut app, vec![0, 2]);

    let text = popup_text(&mut app);
    let entry_line = line_after_progression(&text);
    assert!(
        entry_line.contains("entries 1, 3"),
        "stored entries, 1-based: {entry_line}"
    );
    assert!(!entry_line.contains('('), "no suffix: {entry_line}");
    assert!(!text.contains("entry unknown"), "{text}");
    assert!(!text.contains("inferred"), "never inferred: {text}");
}

#[test]
fn the_popup_shows_dashes_without_ids_for_unresolvable_preset_bass_and_drums() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    edit_song(&mut app, |song| {
        let origin = song.patterns[0].origin.as_mut().expect("generated origin");
        origin.params.preset = Some(999);
        origin.params.bass = 999;
        origin.params.drums = 999;
    });
    let text = popup_text(&mut app);
    assert!(text.contains("preset -"), "{text}");
    assert!(text.contains("bass -  quantize"), "{text}");
    assert!(text.contains("drums - · regen row"), "{text}");
    assert!(!text.contains("preset 999"), "{text}");
    assert!(!text.contains("bass 999"), "{text}");
    assert!(!text.contains("drums 999"), "{text}");
}

#[test]
fn the_popup_shows_the_exact_regen_rows_for_both_choices() {
    use crate::model::song::RowChoice;

    let (_directory, mut app, _log) = app();
    generated(&mut app);
    app.tab = Tab::Song;
    edit_song(&mut app, |song| {
        let origin = song.patterns[0].origin.as_mut().expect("generated origin");
        origin.bass_row = RowChoice::Basic;
        origin.drums_row = RowChoice::Final;
    });
    let song = app.song.as_ref().unwrap();
    let origin = song.patterns[0].origin.as_ref().expect("generated origin");
    let (bass, quantize, drums) = (
        origin.params.bass,
        origin.params.bass_quantize,
        origin.params.drums,
    );
    let bass_name = song
        .libraries
        .bass(bass)
        .expect("bass resolves")
        .name
        .clone();
    let drums_name = song
        .libraries
        .drums(drums)
        .expect("drums resolves")
        .name
        .clone();
    let bass_line = |row: &str| format!("bass {bass_name}  quantize {quantize} · regen row {row}");
    let drums_line = |row: &str| format!("drums {drums_name} · regen row {row}");

    press(&mut app, KeyCode::Char('i'));
    let text = page_text(&draw(&mut app, 100, 30));
    assert!(text.contains(&bass_line("basic")), "{text}");
    assert!(text.contains(&drums_line("final")), "{text}");

    // Toggling both stored choices swaps both popup markers.
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('b'));
    press(&mut app, KeyCode::Char('d'));
    press(&mut app, KeyCode::Char('i'));
    let text = page_text(&draw(&mut app, 100, 30));
    assert!(text.contains(&bass_line("final")), "{text}");
    assert!(text.contains(&drums_line("basic")), "{text}");
}

#[test]
fn new_and_open_reset_the_info_popup() {
    let (directory, mut app, _log) = app();
    seed_song(directory.path(), "song");
    app.song_info = true;
    app.new_song();
    assert!(!app.song_info);
    app.song_info = true;
    app.open_song_name("song");
    assert!(!app.song_info);
}

#[test]
fn the_popup_span_lines_show_the_shared_symbols() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    // Step 0: C major. Step 8: Dm7 with the root two octaves past the base
    // tone (a mixed interval layout that must sort back to 0,3,7,10).
    edit_song(&mut app, |song| {
        song.patterns[0].chord_spans = vec![
            crate::model::chord::ChordSpan::new(0, mask("209019030909")),
            crate::model::chord::ChordSpan {
                loc: 8,
                notes: mask("102001000309"),
                base: Some(2),
            },
        ];
    });
    app.tab = Tab::Song;
    press(&mut app, KeyCode::Char('i'));
    let text = page_text(&draw(&mut app, 100, 30));
    assert!(text.contains("chord step 0  C  base -"), "{text}");
    assert!(text.contains("chord step 8  Dm7  base 2"), "{text}");
    press(&mut app, KeyCode::Esc);
}
