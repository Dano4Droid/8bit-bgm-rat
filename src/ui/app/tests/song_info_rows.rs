//! Pool row provenance columns, span counts, layout widths, and the wide/narrow
//! Song-page rendering checks.

use ratatui::crossterm::event::KeyCode;

use super::song_info_support::{edit_song, page_text, span};
use super::{app, generated, press};
use crate::ui::screen::Tab;
use crate::ui::song;
use crate::ui::test_support::{draw, row_text};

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
    edit_song(&mut app, |song| {
        song.patterns[0]
            .origin
            .as_mut()
            .expect("generated origin")
            .params
            .chord = 999;
    });
    let song = app.song.as_ref().expect("song");
    let (rows, _ids) = song::pool_rows(song);
    assert_eq!(rows[0][4], "-");
    assert_eq!(rows[0][5], "-");
}

#[test]
fn the_pool_and_popup_render_at_both_sizes_and_clip_long_progression_names() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    app.tab = Tab::Song;
    let long = "abcdefghijklmnopqrstuvwxyz0123456789";
    edit_song(&mut app, |song| {
        song.libraries.chords[0].name = long.to_owned();
    });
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
fn pool_rows_show_the_span_count_after_progression() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();

    let (rows, _ids) = song::pool_rows(app.song.as_ref().unwrap());
    assert_eq!(rows[0].len(), 7);
    assert_eq!(rows[0][6], "-", "empty spans");

    edit_song(&mut app, |song| {
        song.patterns[0].chord_spans = vec![span(0)];
    });
    let (rows, _ids) = song::pool_rows(app.song.as_ref().unwrap());
    assert_eq!(rows[0][6], "1", "one span");

    edit_song(&mut app, |song| {
        song.patterns[0].chord_spans = vec![span(0), span(4), span(8)];
    });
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
    edit_song(&mut app, |song| {
        song.patterns[0].chord_spans = vec![span(0), span(4), span(8)];
    });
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
