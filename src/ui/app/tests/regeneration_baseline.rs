//! The Regeneration overlay's read-only baseline column at the app render and
//! interaction seam: origin/origin-less derivation, formatting, alignment,
//! non-parameter blanks, styling, scrolling and arrangement-slot targets.

use ratatui::crossterm::event::KeyCode;
use ratatui::style::Modifier;

use super::{app, generated, press, select_regen_row};
use crate::model::layout::Layout;
use crate::model::song::RowChoice;
use crate::ui::regeneration::Row;
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;
use crate::ui::test_support::{draw, row_text};

pub(super) const OVERRIDE_LABELS: [&str; 12] = [
    "bass",
    "drums",
    "bass quantize",
    "melody tone",
    "sub tone",
    "lowest note",
    "density",
    "use 16ths",
    "transpose",
    "default layout",
    "bass row",
    "drums row",
];

pub(super) fn frame(app: &mut crate::ui::App, height: u16) -> Vec<String> {
    let buffer = draw(app, 110, height);
    (0..height).map(|y| row_text(&buffer, y)).collect()
}

fn row_content(line: &str) -> String {
    let content = line.trim_start_matches(['│', ' ']);
    let content = content.strip_prefix('>').unwrap_or(content);
    content.trim_start_matches(' ').to_owned()
}

fn header_line(lines: &[String]) -> &str {
    lines
        .iter()
        .find(|line| line.contains("when not overridden"))
        .expect("baseline header is rendered")
}

/// The header's byte offsets for the editable and baseline columns. Every
/// rendered row shares the same multibyte left border, so these align as slices.
fn columns(lines: &[String]) -> (usize, usize) {
    let header = header_line(lines);
    let value_at = header.find("value").expect("value header");
    let baseline_at = header.find("when not overridden").expect("baseline header");
    assert!(baseline_at > value_at + "value".len());
    (value_at, baseline_at)
}

fn field_line<'a>(lines: &'a [String], label: &str) -> &'a str {
    let padded = format!("{label:<20} ");
    lines
        .iter()
        .map(|line| line.as_str())
        .find(|line| row_content(line).starts_with(&padded))
        .unwrap_or_else(|| panic!("row {label} is rendered in {lines:?}"))
}

/// Split one field row's rendered text into its editable and baseline columns
/// using the header alignment.
pub(super) fn field_columns(lines: &[String], label: &str) -> (String, String) {
    let (value_at, baseline_at) = columns(lines);
    let line = field_line(lines, label);
    assert!(
        line[value_at..].chars().next().is_some_and(|c| c != ' '),
        "{label} editable value starts at the value header ({line:?})"
    );
    let value = line[value_at..baseline_at].trim().to_owned();
    let baseline = line[baseline_at..]
        .trim_end_matches(['│', ' '])
        .trim()
        .to_owned();
    (value, baseline)
}

fn open_pool_overlay(app: &mut crate::ui::App, id: u64) {
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(id);
    press(app, KeyCode::Char('r'));
    assert!(app.regeneration.is_some(), "r opens the overlay");
}

#[test]
fn origin_baseline_formats_all_override_rows_and_survives_overrides() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    let id = app.song.as_ref().unwrap().patterns[0].id;
    let library = app.song.as_ref().unwrap().libraries.clone();
    let bass = library.bass.last().unwrap();
    let drums = library.drums.last().unwrap();
    let melo_tone = library.tones.last().unwrap();
    let sub_tone = library.tones.first().unwrap();
    {
        let pattern = app
            .song
            .as_mut()
            .unwrap()
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .unwrap();
        pattern.layout = None;
        let origin = pattern.origin.as_mut().unwrap();
        origin.params.bass = bass.id;
        origin.params.drums = drums.id;
        origin.params.bass_quantize = 15;
        origin.params.melo_tone = melo_tone.id;
        origin.params.sub_tone = sub_tone.id;
        origin.params.melo_lowest_note = 33;
        origin.params.melo_density = 4;
        origin.params.melo_use16 = false;
        origin.params.transpose = -4;
        origin.params.layout = Layout::DRUMS;
        origin.bass_row = RowChoice::Final;
        origin.drums_row = RowChoice::Final;
    }
    open_pool_overlay(&mut app, id);

    let lines = frame(&mut app, 70);
    let (_, baseline_at) = columns(&lines);
    assert!(
        header_line(&lines).contains("value")
            && header_line(&lines).contains("when not overridden")
    );
    let expected = [
        ("bass", format!("{} {}", bass.id, bass.name)),
        ("drums", format!("{} {}", drums.id, drums.name)),
        ("bass quantize", "15".to_owned()),
        (
            "melody tone",
            format!("{} {}", melo_tone.id, melo_tone.name),
        ),
        ("sub tone", format!("{} {}", sub_tone.id, sub_tone.name)),
        ("lowest note", "33".to_owned()),
        ("density", "4".to_owned()),
        ("use 16ths", "off".to_owned()),
        ("transpose", "-4".to_owned()),
        ("default layout", "drums".to_owned()),
        ("bass row", "final".to_owned()),
        ("drums row", "final".to_owned()),
    ];
    for (label, baseline) in &expected {
        let (value, shown) = field_columns(&lines, label);
        assert_eq!(value, "unchanged", "{label} starts unchanged");
        assert_eq!(&shown, baseline, "{label} baseline");
        assert!(
            field_line(&lines, label)[baseline_at..].starts_with(baseline),
            "{label} baseline is aligned under the header"
        );
    }

    // The baseline is dimmed while the editable column is not, and selection
    // reverse-video still spans the whole row including the baseline.
    let buffer = draw(&mut app, 110, 70);
    let lines: Vec<String> = (0..70).map(|y| row_text(&buffer, y)).collect();
    let (value_at, baseline_at) = columns(&lines);
    let header = header_line(&lines);
    let drums_y = lines
        .iter()
        .position(|line| row_content(line).starts_with("drums "))
        .expect("drums row");
    let value_x = header[..value_at].chars().count() as u16;
    let baseline_x = header[..baseline_at].chars().count() as u16;
    assert!(
        buffer[(baseline_x, drums_y as u16)]
            .modifier
            .contains(Modifier::DIM)
    );
    assert!(
        !buffer[(value_x, drums_y as u16)]
            .modifier
            .contains(Modifier::DIM)
    );
    select_regen_row(&mut app, Row::Drums);
    let buffer = draw(&mut app, 110, 70);
    let lines: Vec<String> = (0..70).map(|y| row_text(&buffer, y)).collect();
    let drums_y = lines
        .iter()
        .position(|line| line.contains("> drums"))
        .expect("selected drums row");
    assert!(
        buffer[(baseline_x, drums_y as u16)]
            .modifier
            .contains(Modifier::DIM | Modifier::REVERSED)
    );
    assert!(
        buffer[(value_x, drums_y as u16)]
            .modifier
            .contains(Modifier::REVERSED)
    );
    select_regen_row(&mut app, Row::Bass);

    // A stored pattern layout wins over the baseline params layout.
    assert_eq!(field_columns(&lines, "default layout").1, "drums");
    app.song
        .as_mut()
        .unwrap()
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .unwrap()
        .layout = Some(Layout::REVERB);
    let lines = frame(&mut app, 70);
    assert_eq!(field_columns(&lines, "default layout").1, "reverb");

    // Overriding a row changes its editable value, never its baseline.
    select_regen_row(&mut app, Row::Bass);
    press(&mut app, KeyCode::Right);
    let lines = frame(&mut app, 70);
    let (value, shown) = field_columns(&lines, "bass");
    assert_ne!(value, "unchanged");
    assert_eq!(
        shown,
        format!("{} {}", bass.id, bass.name),
        "baseline stays visible on an overridden row"
    );

    // A missing library id renders as `-` in the baseline.
    app.song
        .as_mut()
        .unwrap()
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .unwrap()
        .origin
        .as_mut()
        .unwrap()
        .params
        .bass = 999_999;
    let lines = frame(&mut app, 70);
    assert_eq!(field_columns(&lines, "bass").1, "999999 -");
}

#[test]
fn origin_less_baseline_uses_song_generator_params_and_basic_rows() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    let id = app.song.as_ref().unwrap().patterns[0].id;
    let library = app.song.as_ref().unwrap().libraries.clone();
    let bass = library.bass[0].clone();
    let drums = library.drums.last().unwrap().clone();
    let melo_tone = library.tones.first().unwrap().clone();
    let sub_tone = library.tones.last().unwrap().clone();
    {
        let song = app.song.as_mut().unwrap();
        let pattern = song
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .unwrap();
        pattern.origin = None;
        pattern.layout = None;
        song.generator.bass = bass.id;
        song.generator.drums = drums.id;
        song.generator.bass_quantize = 13;
        song.generator.melo_tone = melo_tone.id;
        song.generator.sub_tone = sub_tone.id;
        song.generator.melo_lowest_note = 30;
        song.generator.melo_density = 3;
        song.generator.melo_use16 = true;
        song.generator.transpose = 3;
        song.generator.layout = Layout::SUB_DRUMS;
    }
    open_pool_overlay(&mut app, id);

    let lines = frame(&mut app, 70);
    let expected = [
        ("bass", format!("{} {}", bass.id, bass.name)),
        ("drums", format!("{} {}", drums.id, drums.name)),
        ("bass quantize", "13".to_owned()),
        (
            "melody tone",
            format!("{} {}", melo_tone.id, melo_tone.name),
        ),
        ("sub tone", format!("{} {}", sub_tone.id, sub_tone.name)),
        ("lowest note", "30".to_owned()),
        ("density", "3".to_owned()),
        ("use 16ths", "on".to_owned()),
        ("transpose", "+3".to_owned()),
        ("default layout", "sub+drums".to_owned()),
        ("bass row", "basic".to_owned()),
        ("drums row", "basic".to_owned()),
    ];
    for (label, baseline) in &expected {
        let (value, shown) = field_columns(&lines, label);
        assert_eq!(value, "unchanged", "{label} starts unchanged");
        assert_eq!(&shown, baseline, "{label} baseline");
    }
}

#[test]
fn non_parameter_rows_leave_the_baseline_blank_and_the_header_stays_when_scrolling() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    let id = app.song.as_ref().unwrap().patterns[0].id;
    open_pool_overlay(&mut app, id);
    let lines = frame(&mut app, 70);
    let (_, baseline_at) = columns(&lines);
    for label in [
        "seed",
        "keep seed",
        "freeze melody",
        "freeze bass",
        "freeze sub",
        "freeze drums",
        "freeze reverb",
        "freeze timing",
        "freeze channel 1",
        "freeze channel 2",
        "freeze channel 3",
        "freeze channel 4",
    ] {
        let line = field_line(&lines, label);
        assert_eq!(
            line[baseline_at..].trim_end_matches(['│', ' ']).trim(),
            "",
            "{label} leaves the baseline blank"
        );
    }
    for label in ["Preview candidate", "Commit regeneration", "Close"] {
        let line = lines
            .iter()
            .find(|line| row_content(line).starts_with(label))
            .unwrap_or_else(|| panic!("{label} rendered in {lines:?}"));
        assert_eq!(
            line[baseline_at..].trim_end_matches(['│', ' ']).trim(),
            "",
            "{label} leaves the baseline blank"
        );
    }

    // A short terminal keeps the header outside the scrolled rows, whether the
    // cursor is on the last row or wrapped back to the first.
    press(&mut app, KeyCode::Up);
    let short = frame(&mut app, 14);
    let header_y = short
        .iter()
        .position(|line| line.contains("when not overridden"))
        .expect("header visible while scrolled to the bottom");
    let close_y = short
        .iter()
        .position(|line| line.contains("> Close"))
        .expect("Close visible");
    assert!(header_y < close_y);
    press(&mut app, KeyCode::Down);
    let short = frame(&mut app, 14);
    let header_y = short
        .iter()
        .position(|line| line.contains("when not overridden"))
        .expect("header visible when back at the top");
    let seed_y = short
        .iter()
        .position(|line| line.contains("> seed"))
        .expect("seed visible");
    assert!(header_y < seed_y);
}

pub(super) fn frame_string_lines(frame: &str) -> Vec<String> {
    frame.lines().map(str::to_owned).collect()
}
