//! Ticket 04 keymap at the GUI render/interaction seam: navigation with
//! auto-scroll, cycling including `unchanged`, toggles, seed digit editing and
//! feedback clearing.

use ratatui::crossterm::event::KeyCode;

use super::{app, generated, press, select_regen_row};
use crate::model::layout::Layout;
use crate::ui::format::layout_text;
use crate::ui::generator::{BASS_QUANTIZE, DENSITIES, LOWEST_NOTES};
use crate::ui::regeneration::Row;
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;
use crate::ui::test_support::{draw, row_text};

fn open_overlay(app: &mut crate::ui::App, id: u64) {
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(id);
    press(app, KeyCode::Char('r'));
    assert!(app.regeneration.is_some(), "r opens the overlay");
}

fn setup() -> (tempfile::TempDir, crate::ui::App, super::CallLog) {
    let (directory, mut app, log) = app();
    generated(&mut app);
    let id = app.song.as_ref().unwrap().patterns[0].id;
    open_overlay(&mut app, id);
    (directory, app, log)
}

fn lines(app: &mut crate::ui::App, height: u16) -> Vec<String> {
    let buffer = draw(app, 100, height);
    (0..height).map(|y| row_text(&buffer, y)).collect()
}

fn row_content(line: &str) -> String {
    let content = line.trim_start_matches(['│', ' ']);
    let content = content.strip_prefix('>').unwrap_or(content);
    content.trim_start_matches(' ').to_owned()
}

fn selected_label(lines: &[String]) -> String {
    let line = lines
        .iter()
        .find(|line| line.trim_start_matches(['│', ' ']).starts_with('>'))
        .expect("a selected row is rendered");
    let content = row_content(line);
    if content.starts_with("Preview")
        || content.starts_with("Commit")
        || content.starts_with("Close")
    {
        content.trim_end_matches(['│', ' ']).to_owned()
    } else {
        content[..20.min(content.len())].trim().to_owned()
    }
}

/// The rendered editable value text for a field row label (padded column form),
/// split from the read-only baseline column using the aligned header.
fn shown_value(lines: &[String], label: &str) -> String {
    let header = lines
        .iter()
        .map(|line| row_content(line))
        .find(|content| content.contains("when not overridden"))
        .expect("baseline header is rendered");
    let baseline_at = header.find("when not overridden").expect("header label");
    let value_width = baseline_at.saturating_sub(1);
    let padded = format!("{label:<20} ");
    let line = lines
        .iter()
        .map(|line| row_content(line))
        .find(|content| content.starts_with(&padded))
        .unwrap_or_else(|| panic!("row {label} is rendered in {lines:?}"));
    let tail = &line[padded.len()..];
    tail[..value_width.min(tail.len())]
        .trim_end_matches(['│', ' '])
        .to_owned()
}

#[test]
fn up_down_visit_every_row_in_order_wrap_and_auto_scroll() {
    let (_directory, mut app, _log) = setup();
    let mut seen = Vec::new();
    for _ in 0..Row::all().len() {
        seen.push(selected_label(&lines(&mut app, 70)));
        press(&mut app, KeyCode::Down);
    }
    let expected: Vec<String> = Row::all()
        .iter()
        .map(|row| row.label().to_owned())
        .collect();
    assert_eq!(seen, expected, "Down visits every row in display order");
    assert_eq!(
        selected_label(&lines(&mut app, 70)),
        "seed",
        "Down wraps back to the first row"
    );
    press(&mut app, KeyCode::Up);
    assert_eq!(
        selected_label(&lines(&mut app, 70)),
        "Close",
        "Up from the first row wraps to the last"
    );

    // A short terminal scrolls the cursor row into view and records the window.
    let short = lines(&mut app, 14);
    assert!(short.iter().any(|line| line.contains("Close")), "{short:?}");
    assert!(app.regeneration.as_ref().unwrap().scroll > 0);
    let selected_index = Row::all().len() - 1;
    assert_eq!(app.regeneration.as_ref().unwrap().row, selected_index);
    // Moving up brings the first rows into view again.
    for _ in 0..3 {
        press(&mut app, KeyCode::Up);
    }
    let short = lines(&mut app, 14);
    assert!(
        short.iter().any(|line| line.contains("freeze")),
        "scrolling back up shows the earlier rows: {short:?}"
    );
}

#[test]
fn left_right_cycle_override_rows_through_unchanged_and_reset_keys_restore_it() {
    let (directory, mut app, _log) = setup();
    let _ = directory;
    let overrides = [
        Row::Bass,
        Row::Drums,
        Row::BassQuantize,
        Row::MeloTone,
        Row::SubTone,
        Row::LowestNote,
        Row::Density,
        Row::Use16,
        Row::Transpose,
        Row::Layout,
        Row::BassRow,
        Row::DrumsRow,
    ];
    for row in overrides {
        select_regen_row(&mut app, row);
        let start = shown_value(&lines(&mut app, 70), row.label());
        assert_eq!(start, "unchanged", "{} starts unchanged", row.label());
        press(&mut app, KeyCode::Right);
        let forward = shown_value(&lines(&mut app, 70), row.label());
        assert_ne!(forward, "unchanged", "{} Right sets a value", row.label());
        press(&mut app, KeyCode::Left);
        assert_eq!(
            shown_value(&lines(&mut app, 70), row.label()),
            "unchanged",
            "{} Left returns to unchanged",
            row.label()
        );
        press(&mut app, KeyCode::Left);
        let backward = shown_value(&lines(&mut app, 70), row.label());
        assert_ne!(
            backward,
            "unchanged",
            "{} Left wraps to the last value",
            row.label()
        );
        press(&mut app, KeyCode::Backspace);
        assert_eq!(
            shown_value(&lines(&mut app, 70), row.label()),
            "unchanged",
            "Backspace resets {}",
            row.label()
        );
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Delete);
        assert_eq!(
            shown_value(&lines(&mut app, 70), row.label()),
            "unchanged",
            "Delete resets {}",
            row.label()
        );
    }

    // The domains are the existing generator-form ones with unchanged first.
    let library = app.song.as_ref().unwrap().libraries.clone();
    let checks: [(Row, String, String); 10] = [
        (
            Row::Bass,
            format!("{} {}", library.bass[0].id, library.bass[0].name),
            format!(
                "{} {}",
                library.bass.last().unwrap().id,
                library.bass.last().unwrap().name
            ),
        ),
        (
            Row::Drums,
            format!("{} {}", library.drums[0].id, library.drums[0].name),
            format!(
                "{} {}",
                library.drums.last().unwrap().id,
                library.drums.last().unwrap().name
            ),
        ),
        (
            Row::BassQuantize,
            BASS_QUANTIZE[0].to_string(),
            BASS_QUANTIZE[BASS_QUANTIZE.len() - 1].to_string(),
        ),
        (
            Row::MeloTone,
            format!("{} {}", library.tones[0].id, library.tones[0].name),
            format!(
                "{} {}",
                library.tones.last().unwrap().id,
                library.tones.last().unwrap().name
            ),
        ),
        (
            Row::SubTone,
            format!("{} {}", library.tones[0].id, library.tones[0].name),
            format!(
                "{} {}",
                library.tones.last().unwrap().id,
                library.tones.last().unwrap().name
            ),
        ),
        (
            Row::LowestNote,
            LOWEST_NOTES[0].to_string(),
            LOWEST_NOTES[LOWEST_NOTES.len() - 1].to_string(),
        ),
        (
            Row::Density,
            DENSITIES[0].to_string(),
            DENSITIES[DENSITIES.len() - 1].to_string(),
        ),
        (Row::Use16, "on".to_owned(), "off".to_owned()),
        (Row::Transpose, "-5".to_owned(), "+6".to_owned()),
        (
            Row::Layout,
            layout_text(Layout::ALL[0]),
            layout_text(Layout::ALL[Layout::ALL.len() - 1]),
        ),
    ];
    for (row, first, last) in checks {
        select_regen_row(&mut app, row);
        press(&mut app, KeyCode::Right);
        assert_eq!(
            shown_value(&lines(&mut app, 70), row.label()),
            first,
            "{} forward value",
            row.label()
        );
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Left);
        assert_eq!(
            shown_value(&lines(&mut app, 70), row.label()),
            last,
            "{} backward value",
            row.label()
        );
        press(&mut app, KeyCode::Delete);
    }
    for (row, first, last) in [
        (Row::BassRow, "basic", "final"),
        (Row::DrumsRow, "basic", "final"),
    ] {
        select_regen_row(&mut app, row);
        press(&mut app, KeyCode::Right);
        assert_eq!(shown_value(&lines(&mut app, 70), row.label()), first);
        press(&mut app, KeyCode::Delete);
        press(&mut app, KeyCode::Left);
        assert_eq!(shown_value(&lines(&mut app, 70), row.label()), last);
    }
}

#[test]
fn enter_toggles_booleans_and_freeze_rows_and_seed_digits_edit_and_clear() {
    let (_directory, mut app, _log) = setup();

    // Seed digits append; Backspace removes the last digit and clears to blank;
    // Delete clears the whole value.
    assert_eq!(shown_value(&lines(&mut app, 70), "seed"), "(blank)");
    press(&mut app, KeyCode::Char('4'));
    press(&mut app, KeyCode::Char('2'));
    assert_eq!(shown_value(&lines(&mut app, 70), "seed"), "42");
    press(&mut app, KeyCode::Backspace);
    assert_eq!(shown_value(&lines(&mut app, 70), "seed"), "4");
    press(&mut app, KeyCode::Backspace);
    assert_eq!(shown_value(&lines(&mut app, 70), "seed"), "(blank)");
    press(&mut app, KeyCode::Char('9'));
    press(&mut app, KeyCode::Delete);
    assert_eq!(shown_value(&lines(&mut app, 70), "seed"), "(blank)");
    // Left/Right and Enter do nothing on the seed row.
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert_eq!(shown_value(&lines(&mut app, 70), "seed"), "(blank)");

    // Keep seed toggles with Enter, Left or Right while the seed is blank.
    select_regen_row(&mut app, Row::KeepSeed);
    assert_eq!(shown_value(&lines(&mut app, 70), "keep seed"), "off");
    press(&mut app, KeyCode::Enter);
    assert_eq!(shown_value(&lines(&mut app, 70), "keep seed"), "on");
    press(&mut app, KeyCode::Left);
    assert_eq!(shown_value(&lines(&mut app, 70), "keep seed"), "off");
    press(&mut app, KeyCode::Right);
    assert_eq!(shown_value(&lines(&mut app, 70), "keep seed"), "on");
    // With an explicit seed the row is inactive and renders (seed set).
    select_regen_row(&mut app, Row::Seed);
    press(&mut app, KeyCode::Char('5'));
    assert_eq!(shown_value(&lines(&mut app, 70), "seed"), "5");
    select_regen_row(&mut app, Row::KeepSeed);
    assert_eq!(shown_value(&lines(&mut app, 70), "keep seed"), "(seed set)");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Right);
    assert_eq!(
        shown_value(&lines(&mut app, 70), "keep seed"),
        "(seed set)",
        "inactive keep seed ignores every toggle"
    );
    // Clearing the seed returns to the blank-seed toggle (still on).
    select_regen_row(&mut app, Row::Seed);
    press(&mut app, KeyCode::Delete);
    select_regen_row(&mut app, Row::KeepSeed);
    assert_eq!(shown_value(&lines(&mut app, 70), "keep seed"), "on");

    // Use 16 is an optional boolean override: Enter toggles on/off without
    // returning to unchanged; reset keys return it to unchanged.
    select_regen_row(&mut app, Row::Use16);
    press(&mut app, KeyCode::Enter);
    assert_eq!(shown_value(&lines(&mut app, 70), "use 16ths"), "on");
    press(&mut app, KeyCode::Enter);
    assert_eq!(shown_value(&lines(&mut app, 70), "use 16ths"), "off");
    press(&mut app, KeyCode::Delete);
    assert_eq!(shown_value(&lines(&mut app, 70), "use 16ths"), "unchanged");

    // Freeze rows render [ ]/[x], toggle with Enter/Left and clear with
    // Backspace/Delete.
    let freeze_rows = [
        Row::FreezeMelody,
        Row::FreezeBass,
        Row::FreezeSub,
        Row::FreezeDrums,
        Row::FreezeReverb,
        Row::FreezeTiming,
        Row::FreezeChannel1,
        Row::FreezeChannel2,
        Row::FreezeChannel3,
        Row::FreezeChannel4,
    ];
    for row in freeze_rows {
        select_regen_row(&mut app, row);
        assert_eq!(shown_value(&lines(&mut app, 70), row.label()), "[ ]");
        press(&mut app, KeyCode::Enter);
        assert_eq!(shown_value(&lines(&mut app, 70), row.label()), "[x]");
        press(&mut app, KeyCode::Enter);
        assert_eq!(shown_value(&lines(&mut app, 70), row.label()), "[ ]");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Backspace);
        assert_eq!(shown_value(&lines(&mut app, 70), row.label()), "[ ]");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Delete);
        assert_eq!(shown_value(&lines(&mut app, 70), row.label()), "[ ]");
    }
    let all = lines(&mut app, 70);
    let positions: Vec<usize> = freeze_rows
        .iter()
        .map(|row| {
            all.iter()
                .position(|line| line.contains(row.label()))
                .expect("freeze row is rendered")
        })
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "freeze rows render in row order"
    );
}
