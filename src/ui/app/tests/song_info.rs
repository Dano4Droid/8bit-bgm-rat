//! Pattern provenance: the pool's chord/progression columns and the `i` info popup.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, click, generated, press, press_with, seed_song};
use crate::ui::screen::Tab;
use crate::ui::song::{self, SongPane};
use crate::ui::test_support::{draw, row_text};

fn page_text(buffer: &Buffer) -> String {
    let area = buffer.area;
    (area.y..area.bottom())
        .map(|y| row_text(buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

fn find_text(buffer: &Buffer, needle: &str) -> Option<(u16, u16)> {
    let area = buffer.area;
    (area.y..area.bottom()).find_map(|y| {
        row_text(buffer, y)
            .find(needle)
            .map(|x| (area.x + x as u16, y))
    })
}

fn mask(text: &str) -> crate::model::chord::ChordMask {
    crate::model::chord::ChordMask::parse(text).unwrap()
}

/// Open the info popup, read the page, and close it again with `Esc`.
fn popup_text(app: &mut crate::ui::App) -> String {
    app.tab = Tab::Song;
    press(app, KeyCode::Char('i'));
    assert!(app.song_info, "the popup opens");
    let text = page_text(&draw(app, 100, 30));
    press(app, KeyCode::Esc);
    assert!(!app.song_info, "Esc closes the popup");
    text
}

fn set_progression_entries(
    app: &mut crate::ui::App,
    entries: Vec<crate::model::chord::ChordEntry>,
) {
    let song = app.song.as_mut().expect("song");
    let chord = song.patterns[0]
        .origin
        .as_ref()
        .expect("generated origin")
        .params
        .chord;
    song.libraries
        .chords
        .iter_mut()
        .find(|progression| progression.id == chord)
        .expect("progression resolves")
        .entries = entries;
}

fn set_pattern_spans(app: &mut crate::ui::App, spans: Vec<crate::model::chord::ChordSpan>) {
    app.song.as_mut().expect("song").patterns[0].chord_spans = spans;
}

#[test]
fn pool_rows_show_the_origin_chord_id_and_progression_name() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    let song = app.song.as_ref().expect("song");
    let chord = song.generator.chord;
    let name = song
        .libraries
        .chord(chord)
        .expect("progression resolves")
        .name
        .clone();
    let (rows, _ids) = song::pool_rows(song);
    assert_eq!(rows[0][4], chord.to_string());
    assert_eq!(rows[0][5], name);

    app.new_empty_pattern();
    let song = app.song.as_ref().expect("song");
    let (rows, _ids) = song::pool_rows(song);
    let hand_made = rows.last().expect("hand-made row");
    assert_eq!(hand_made[4], "-");
    assert_eq!(hand_made[5], "-");
}

#[test]
fn an_unresolvable_origin_progression_shows_dashes_in_both_cells() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    let song = app.song.as_mut().expect("song");
    song.patterns[0]
        .origin
        .as_mut()
        .expect("generated origin")
        .params
        .chord = 999;
    let (rows, _ids) = song::pool_rows(song);
    assert_eq!(rows[0][4], "-");
    assert_eq!(rows[0][5], "-");
}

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

    press(&mut app, KeyCode::Char('i'));
    let buffer = draw(&mut app, 100, 30);
    let text = page_text(&buffer);
    assert!(text.contains(&format!("Pattern 01 · {label}")), "{text}");
    assert!(text.contains(&format!("seed {seed}")), "{text}");
    assert!(
        text.contains(&format!("progression {chord}  {name}")),
        "{text}"
    );
}

#[test]
fn the_popup_shows_the_hand_made_message_and_the_chord_spans() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    app.song.as_mut().unwrap().patterns[0].chord_spans = vec![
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
    app.tab = Tab::Song;
    press(&mut app, KeyCode::Char('i'));
    let text = page_text(&draw(&mut app, 100, 30));
    assert!(
        text.contains("hand-made pattern - no generator settings"),
        "{text}"
    );
    assert!(text.contains("chord step 0  c  base -"), "{text}");
    assert!(text.contains("chord step 8  d  base 2"), "{text}");
    assert!(!text.contains("regen row"), "no row marker: {text}");
    assert!(!text.contains("entry unknown"), "no entry line: {text}");
    assert!(!text.contains("(inferred)"), "no entry line: {text}");
}

#[test]
fn the_popup_infers_a_unique_entry_from_the_single_step_zero_span() {
    use crate::model::chord::{ChordEntry, ChordSpan};

    let (_directory, mut app, _log) = app();
    generated(&mut app);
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
    assert!(text.contains("entry 2 (inferred)"), "{text}");
    assert!(!text.contains("entry unknown"), "{text}");
    let lines: Vec<&str> = text.lines().collect();
    let progression_at = lines
        .iter()
        .position(|line| line.contains("progression"))
        .expect("progression line");
    assert!(
        lines[progression_at + 1].contains("entry 2 (inferred)"),
        "the entry line follows the progression line: {}",
        lines[progression_at + 1]
    );
}

#[test]
fn the_popup_shows_entry_unknown_when_a_match_is_ambiguous_or_absent() {
    use crate::model::chord::{ChordEntry, ChordSpan};

    let (_directory, mut app, _log) = app();
    generated(&mut app);
    let a = mask("209019030909");
    let b = mask("901093090920");

    // A `repeat` resolves to its target's mask/base, so both entries match.
    set_progression_entries(
        &mut app,
        vec![ChordEntry::notes(0, a, None), ChordEntry::repeat(4, 0)],
    );
    set_pattern_spans(&mut app, vec![ChordSpan::new(0, a)]);
    let text = popup_text(&mut app);
    assert!(text.contains("entry unknown"), "repeat ambiguity: {text}");
    assert!(!text.contains("(inferred)"), "repeat ambiguity: {text}");

    // Two entries carrying the same mask/base match equally.
    set_progression_entries(
        &mut app,
        vec![ChordEntry::notes(0, a, None), ChordEntry::notes(4, a, None)],
    );
    set_pattern_spans(&mut app, vec![ChordSpan::new(0, a)]);
    let text = popup_text(&mut app);
    assert!(text.contains("entry unknown"), "duplicate entries: {text}");
    assert!(!text.contains("(inferred)"), "duplicate entries: {text}");

    // More than one span: no inference, even when the first span matches.
    set_progression_entries(
        &mut app,
        vec![ChordEntry::notes(0, a, None), ChordEntry::notes(4, b, None)],
    );
    set_pattern_spans(&mut app, vec![ChordSpan::new(0, a), ChordSpan::new(8, b)]);
    let text = popup_text(&mut app);
    assert!(text.contains("entry unknown"), "multi-span: {text}");
    assert!(!text.contains("(inferred)"), "multi-span: {text}");

    // The span's base differs from every entry's resolved base.
    set_progression_entries(
        &mut app,
        vec![
            ChordEntry::notes(0, a, Some(2)),
            ChordEntry::notes(4, b, None),
        ],
    );
    set_pattern_spans(&mut app, vec![ChordSpan::new(0, a)]);
    let text = popup_text(&mut app);
    assert!(text.contains("entry unknown"), "base mismatch: {text}");
    assert!(!text.contains("(inferred)"), "base mismatch: {text}");

    // A sole span away from step 0 never infers.
    set_progression_entries(
        &mut app,
        vec![ChordEntry::notes(0, a, None), ChordEntry::notes(4, b, None)],
    );
    set_pattern_spans(&mut app, vec![ChordSpan::new(4, a)]);
    let text = popup_text(&mut app);
    assert!(text.contains("entry unknown"), "span off step 0: {text}");
    assert!(!text.contains("(inferred)"), "span off step 0: {text}");

    // The origin progression no longer resolves.
    set_pattern_spans(&mut app, vec![ChordSpan::new(0, a)]);
    app.song.as_mut().unwrap().patterns[0]
        .origin
        .as_mut()
        .expect("generated origin")
        .params
        .chord = 999;
    let text = popup_text(&mut app);
    assert!(
        text.contains("progression 999"),
        "missing progression: {text}"
    );
    assert!(
        text.contains("entry unknown"),
        "missing progression: {text}"
    );
    assert!(!text.contains("(inferred)"), "missing progression: {text}");
}

#[test]
fn the_popup_shows_the_exact_regen_rows_for_both_choices() {
    use crate::model::song::RowChoice;

    let (_directory, mut app, _log) = app();
    generated(&mut app);
    app.tab = Tab::Song;
    let song = app.song.as_mut().unwrap();
    let origin = song.patterns[0].origin.as_mut().expect("generated origin");
    origin.bass_row = RowChoice::Basic;
    origin.drums_row = RowChoice::Final;
    let (bass, quantize, drums) = (
        origin.params.bass,
        origin.params.bass_quantize,
        origin.params.drums,
    );
    let song = app.song.as_ref().unwrap();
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
    let bass_line =
        |row: &str| format!("bass {bass}  {bass_name}  quantize {quantize} · regen row {row}");
    let drums_line = |row: &str| format!("drums {drums}  {drums_name} · regen row {row}");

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
fn the_pool_and_popup_render_at_both_sizes_and_clip_long_progression_names() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    app.tab = Tab::Song;
    let long = "abcdefghijklmnopqrstuvwxyz0123456789";
    app.song.as_mut().unwrap().libraries.chords[0].name = long.to_owned();
    let seed = app.song.as_ref().unwrap().patterns[0]
        .origin
        .as_ref()
        .unwrap()
        .seed;

    let small = draw(&mut app, 100, 30);
    let small_text = page_text(&small);
    assert!(small_text.contains("Pattern pool"), "{small_text}");
    assert!(
        small_text.contains("pattern pool  6 patterns"),
        "{small_text}"
    );

    let large = draw(&mut app, 180, 45);
    let large_text = page_text(&large);
    assert!(large_text.contains("chord"), "{large_text}");
    assert!(large_text.contains("progression"), "{large_text}");
    assert!(large_text.contains(&long[..24]), "{large_text}");
    assert!(
        !large_text.contains(&long[24..]),
        "the Table clips the name instead of wrapping it"
    );

    press(&mut app, KeyCode::Char('i'));
    for (width, height) in [(100u16, 30u16), (180, 45)] {
        let text = page_text(&draw(&mut app, width, height));
        assert!(text.contains(&format!("seed {seed}")), "{text}");
        assert!(text.contains(&long[..24]), "{text}");
    }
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

fn span(loc: u8) -> crate::model::chord::ChordSpan {
    crate::model::chord::ChordSpan::new(
        loc,
        crate::model::chord::ChordMask::parse("200000000000").unwrap(),
    )
}

#[test]
fn pool_rows_show_the_span_count_after_progression() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();

    let (rows, _ids) = song::pool_rows(app.song.as_ref().unwrap());
    assert_eq!(rows[0].len(), 7);
    assert_eq!(rows[0][6], "-", "empty spans");

    app.song.as_mut().unwrap().patterns[0].chord_spans = vec![span(0)];
    let (rows, _ids) = song::pool_rows(app.song.as_ref().unwrap());
    assert_eq!(rows[0][6], "1", "one span");

    app.song.as_mut().unwrap().patterns[0].chord_spans = vec![span(0), span(4), span(8)];
    let (rows, _ids) = song::pool_rows(app.song.as_ref().unwrap());
    assert_eq!(rows[0][6], "3", "three spans");
}

#[test]
fn pool_column_widths_take_the_deficit_in_order() {
    let widths = |inner: u16| -> Vec<u16> {
        song::pool_columns(inner)
            .iter()
            .map(|column| column.width)
            .collect()
    };
    assert_eq!(widths(100), vec![6, 20, 5, 16, 5, 24, 6]);
    assert_eq!(widths(82), vec![6, 20, 5, 16, 5, 24, 6]);
    assert_eq!(widths(81), vec![6, 20, 5, 16, 5, 23, 6]);
    assert_eq!(widths(46), vec![6, 8, 5, 10, 5, 6, 6]);
    assert_eq!(widths(45), vec![6, 8, 5, 9, 5, 6, 6]);
    assert_eq!(widths(44), vec![5, 8, 5, 9, 5, 6, 6]);
    assert_eq!(widths(43), vec![4, 8, 5, 9, 5, 6, 6]);
    assert_eq!(widths(42), vec![3, 8, 5, 9, 5, 6, 6]);
    assert_eq!(
        widths(41),
        vec![3, 8, 5, 9, 5, 6, 6],
        "widths stay at floors"
    );
    assert_eq!(
        widths(0),
        vec![3, 8, 5, 9, 5, 6, 6],
        "widths stay at floors"
    );
}

#[test]
fn the_pool_at_100_by_30_shows_spans_a_value_and_the_truncated_progression() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    app.song.as_mut().unwrap().patterns[0].chord_spans = vec![span(0), span(4), span(8)];
    app.tab = Tab::Song;

    let buffer = draw(&mut app, 100, 30);
    let rows: Vec<String> = (0..30).map(|y| row_text(&buffer, y)).collect();
    // The pool pane's inner cells: inside its borders, 46 wide at 100 columns.
    let pool = |row: &str| -> String { row.chars().skip(1).take(46).collect() };
    let header_at = rows
        .iter()
        .position(|row| pool(row).contains("spans"))
        .unwrap_or_else(|| panic!("spans header in the pool:\n{}", rows.join("\n")));
    let header = pool(&rows[header_at]);
    assert!(header.contains("progrespans"), "{header:?}");
    assert!(!header.contains("progression"), "{header:?}");
    let data = pool(&rows[header_at + 1]);
    assert!(data.trim_end().ends_with('3'), "span value in {data:?}");
}
