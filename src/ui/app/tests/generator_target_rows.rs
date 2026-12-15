//! The Generator overlay scoped by target: each form renders only the rows
//! and actions its target can use, observed through the rendered overlay.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{
    activate, app, form, open_pattern_target, open_song_target, pitch, press, press_with,
    select_row, set_pitch,
};
use crate::model::ids::PatternId;
use crate::model::note::LaneNote;
use crate::model::step::Lane;
use crate::ui::App;
use crate::ui::generator::Row;
use crate::ui::test_support::{draw, row_text};

/// Every frame row of the drawn overlay.
fn overlay_lines(app: &mut App) -> Vec<String> {
    let buffer = draw(app, 100, 60);
    (0..60).map(|y| row_text(&buffer, y)).collect()
}

/// A frame row's overlay content, without the border or cursor marker.
fn row_content(line: &str) -> &str {
    let after_border = line.trim_start_matches('│');
    let after_marker = after_border.trim_start_matches(' ');
    let after_marker = after_marker.strip_prefix('>').unwrap_or(after_marker);
    after_marker.trim_start_matches(' ')
}

/// The rendered row for `label`, if the form shows it. Field labels are
/// padded to their column, so `bass` never matches `bass quantize`.
fn rendered_row<'a>(lines: &'a [String], label: &str) -> Option<&'a str> {
    let padded = format!("{label:<20} ");
    lines.iter().map(|line| row_content(line)).find(|content| {
        content.trim_end_matches([' ', '│']) == label || content.starts_with(&padded)
    })
}

/// The label of the row the cursor is on.
fn selected_label(lines: &[String]) -> String {
    let line = lines
        .iter()
        .find(|line| {
            line.trim_start_matches('│')
                .trim_start_matches(' ')
                .starts_with('>')
        })
        .expect("the overlay shows a selected row");
    let content = row_content(line).trim_end_matches([' ', '│']);
    if content.starts_with("Generate ") || content.starts_with("Rebuild ") {
        content.to_owned()
    } else {
        content[..20.min(content.len())].trim().to_owned()
    }
}

/// Walk Down from the first row, collecting the selected label at each stop.
fn walked_labels(app: &mut App) -> Vec<String> {
    let mut labels = vec![selected_label(&overlay_lines(app))];
    for _ in 0..25 {
        press(app, KeyCode::Down);
        labels.push(selected_label(&overlay_lines(app)));
    }
    labels
}

/// Generate one pattern, then mark its melody and sentinel its bass lane so a
/// rebuild's effect is observable. The undo history starts empty.
fn pattern_ready_to_rebuild(app: &mut App) -> PatternId {
    open_pattern_target(app);
    activate(app, Row::GeneratePattern);
    let id = app.selected_pool().expect("the new pattern is selected");
    set_pitch(app, id, 0, Lane::Melody, 30);
    for step in 0..16 {
        set_pitch(app, id, step, Lane::Bass, 59);
    }
    app.undo.clear();
    id
}

#[test]
fn song_form_renders_only_whole_song_rows_and_generate_song() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);
    {
        let form = form(&mut app);
        form.bass = 17;
        form.drums = 19;
        form.speed = 276;
        form.pattern_chord = 9;
        form.pattern_entry = 2;
    }
    let lines = overlay_lines(&mut app);
    for label in [
        "preset",
        "seed",
        "bars",
        "share identical",
        "transpose",
        "keep notes",
        "chord progression",
        "tempo",
        "meter",
        "step note",
        "bass",
        "bass quantize",
        "bass final bar",
        "drums",
        "drums final bar",
        "melody tone",
        "sub tone",
        "lowest note",
        "density",
        "use 16ths",
        "default layout",
        "Generate song",
    ] {
        assert!(
            rendered_row(&lines, label).is_some(),
            "the song form shows {label}"
        );
    }
    for label in [
        "pattern chord",
        "pattern entry",
        "Generate pattern",
        "Rebuild accompaniment",
    ] {
        assert!(
            rendered_row(&lines, label).is_none(),
            "the song form hides {label}"
        );
    }
    // Rows after the hidden pattern rows show their own values.
    assert!(rendered_row(&lines, "tempo").unwrap().contains("276"));
    assert!(rendered_row(&lines, "bass").unwrap().contains("17"));
    assert!(rendered_row(&lines, "drums").unwrap().contains("19"));
}

#[test]
fn pattern_form_renders_only_pattern_rows_and_pattern_actions() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_pattern_target(&mut app);
    {
        let form = form(&mut app);
        form.transpose = 3;
        form.speed = 276;
        form.drums = 19;
        form.melo_lowest_note = 33;
    }
    let lines = overlay_lines(&mut app);
    for label in [
        "preset",
        "seed",
        "transpose",
        "keep notes",
        "pattern chord",
        "pattern entry",
        "tempo",
        "meter",
        "step note",
        "bass",
        "bass quantize",
        "drums",
        "melody tone",
        "sub tone",
        "lowest note",
        "density",
        "use 16ths",
        "default layout",
        "Generate pattern",
        "Rebuild accompaniment",
    ] {
        assert!(
            rendered_row(&lines, label).is_some(),
            "the pattern form shows {label}"
        );
    }
    for label in [
        "bars",
        "share identical",
        "bass final bar",
        "drums final bar",
        "chord progression",
        "Generate song",
    ] {
        assert!(
            rendered_row(&lines, label).is_none(),
            "the pattern form hides {label}"
        );
    }
    // Rows after each hidden row show their own values, never a shifted one:
    // transpose follows the hidden share row, tempo the hidden chord
    // progression, and drums the hidden bass final bar.
    assert!(rendered_row(&lines, "transpose").unwrap().contains("+3"));
    assert!(rendered_row(&lines, "tempo").unwrap().contains("276"));
    assert!(rendered_row(&lines, "drums").unwrap().contains("19"));
    assert!(rendered_row(&lines, "lowest note").unwrap().contains("33"));

    // Typed editing keeps its rules on the rows that remain.
    select_row(&mut app, Row::Seed);
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Char('4'));
    press(&mut app, KeyCode::Char('2'));
    assert_eq!(form(&mut app).seed, 42);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(form(&mut app).seed, 0, "Backspace zeroes a typed row");
}

#[test]
fn navigation_wraps_on_visible_rows_only() {
    let (_directory, mut app, _log) = app();
    app.new_song();

    open_song_target(&mut app);
    assert_eq!(selected_label(&overlay_lines(&mut app)), "preset");
    press(&mut app, KeyCode::Up);
    assert_eq!(
        selected_label(&overlay_lines(&mut app)),
        "Generate song",
        "Up from the first row wraps to the song form's only action"
    );
    press(&mut app, KeyCode::Up);
    assert_eq!(selected_label(&overlay_lines(&mut app)), "default layout");
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    assert_eq!(
        selected_label(&overlay_lines(&mut app)),
        "preset",
        "Down from the last row wraps to the first"
    );
    let seen = walked_labels(&mut app);
    assert!(
        seen.iter()
            .filter(|label| label.as_str() == "preset")
            .count()
            >= 2,
        "a full walk wraps back to preset: {seen:?}"
    );
    for hidden in [
        "pattern chord",
        "pattern entry",
        "Generate pattern",
        "Rebuild accompaniment",
    ] {
        assert!(
            !seen.iter().any(|label| label == hidden),
            "walked onto {hidden}"
        );
    }

    open_pattern_target(&mut app);
    assert_eq!(selected_label(&overlay_lines(&mut app)), "preset");
    press(&mut app, KeyCode::Up);
    assert_eq!(
        selected_label(&overlay_lines(&mut app)),
        "Rebuild accompaniment",
        "Up from the first row wraps to the pattern form's last action"
    );
    press(&mut app, KeyCode::Up);
    assert_eq!(selected_label(&overlay_lines(&mut app)), "Generate pattern");
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    assert_eq!(selected_label(&overlay_lines(&mut app)), "preset");
    let seen = walked_labels(&mut app);
    assert!(
        seen.iter()
            .filter(|label| label.as_str() == "preset")
            .count()
            >= 2,
        "a full walk wraps back to preset: {seen:?}"
    );
    for hidden in [
        "bars",
        "share identical",
        "bass final bar",
        "drums final bar",
        "chord progression",
        "Generate song",
    ] {
        assert!(
            !seen.iter().any(|label| label == hidden),
            "walked onto {hidden}"
        );
    }
}

#[test]
fn pattern_form_keeps_hidden_values_seeded_and_records_them_in_the_origin() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    {
        let generator = &mut app.song.as_mut().unwrap().generator;
        generator.bars = 12;
        generator.share_identical = false;
        generator.bass_final_bar = 9;
        generator.drums_final_bar = 7;
        generator.chord = 2;
    }
    open_pattern_target(&mut app);
    {
        let form = form(&mut app);
        assert_eq!(form.bars, 12, "the hidden bars row keeps its seeded value");
        assert!(!form.share_identical);
        assert_eq!(form.bass_final_bar, 9);
        assert_eq!(form.drums_final_bar, 7);
        assert_eq!(form.chord, 2, "the hidden chord progression stays seeded");
        assert_eq!(form.pattern_chord, 2);
        form.pattern_chord = 1;
    }
    activate(&mut app, Row::GeneratePattern);

    let song = app.song.as_ref().unwrap();
    let origin = song.patterns[0]
        .origin
        .as_ref()
        .expect("the origin is recorded");
    assert_eq!(
        origin.params.chord, 1,
        "the visible pattern chord drives it"
    );
    assert!(!origin.params.share_identical);
    assert_eq!(origin.params.bass_final_bar, 9);
    assert_eq!(origin.params.drums_final_bar, 7);
    assert_eq!(song.generator.bars, 12, "the song defaults stay untouched");
}

#[test]
fn preset_on_the_pattern_form_writes_the_hidden_song_fields_too() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_pattern_target(&mut app);
    let before = form(&mut app).preset;
    press(&mut app, KeyCode::Right);
    let (preset_id, speed, chord) = {
        let preset_id = form(&mut app).preset.expect("a preset is applied");
        let preset = app
            .song
            .as_ref()
            .unwrap()
            .libraries
            .presets
            .iter()
            .find(|preset| preset.id == preset_id)
            .expect("the applied preset is in the library");
        (preset_id, preset.speed, preset.chord)
    };
    assert_ne!(Some(preset_id), before);
    let form = form(&mut app);
    assert_eq!(form.chord, chord, "the hidden chord progression is written");
    assert_eq!(form.pattern_chord, chord);
    assert_eq!(form.speed, speed);
    let lines = overlay_lines(&mut app);
    assert!(
        rendered_row(&lines, "tempo")
            .unwrap()
            .contains(&speed.to_string()),
        "the visible tempo row shows the preset's speed"
    );
}

#[test]
fn enter_on_rebuild_runs_it_from_the_pattern_form() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let id = pattern_ready_to_rebuild(&mut app);

    open_pattern_target(&mut app);
    press(&mut app, KeyCode::Up);
    assert_eq!(
        selected_label(&overlay_lines(&mut app)),
        "Rebuild accompaniment"
    );
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.undo.len(), 1, "the rebuild ran and pushed one snapshot");
    assert_eq!(pitch(&app, id, 0, Lane::Melody), LaneNote::Pitch(30));
    assert_ne!(
        pitch(&app, id, 0, Lane::Bass),
        LaneNote::Pitch(59),
        "the accompaniment was re-rolled"
    );
    assert!(app.generator.is_some(), "the overlay stays open");
}

#[test]
fn ctrl_shortcuts_still_work_from_the_song_form() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let id = pattern_ready_to_rebuild(&mut app);

    open_song_target(&mut app);
    press_with(&mut app, KeyCode::Char('b'), KeyModifiers::CONTROL);
    assert_eq!(app.undo.len(), 1, "Ctrl+B rebuilds the selected pattern");
    assert_eq!(pitch(&app, id, 0, Lane::Melody), LaneNote::Pitch(30));
    assert_ne!(pitch(&app, id, 0, Lane::Bass), LaneNote::Pitch(59));

    press_with(&mut app, KeyCode::Char('r'), KeyModifiers::CONTROL);
    assert_eq!(app.undo.len(), 2, "Ctrl+R regenerates the selected pattern");
    press_with(
        &mut app,
        KeyCode::Char('R'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    assert_eq!(
        app.undo.len(),
        3,
        "Ctrl+Shift+R regenerates with the same seed"
    );
    assert!(app.generator.is_some(), "the overlay stays open");
}
