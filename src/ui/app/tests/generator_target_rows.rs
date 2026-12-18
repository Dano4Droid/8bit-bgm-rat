//! The Generator overlay scoped by target: each form renders only the rows
//! and actions its target can use, observed through the rendered overlay.

use ratatui::crossterm::event::KeyCode;

use super::{activate, app, form, open_pattern_target, open_song_target, press, select_row};
use crate::ui::App;
use crate::ui::generator::Row;
use crate::ui::test_support::{draw, row_text};

/// Every frame row of the drawn overlay.
pub(super) fn overlay_lines(app: &mut App) -> Vec<String> {
    let buffer = draw(app, 100, 60);
    (0..60).map(|y| row_text(&buffer, y)).collect()
}

/// A frame row's overlay content, without the border or cursor marker.
pub(super) fn row_content(line: &str) -> &str {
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

#[test]
fn song_form_renders_only_whole_song_rows_and_generate_song() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);
    {
        let form = form(&mut app);
        form.generator.bass = 17;
        form.generator.drums = 19;
        form.generator.speed = 276;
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
        form.generator.transpose = 3;
        form.generator.speed = 276;
        form.generator.drums = 19;
        form.generator.melo_lowest_note = 33;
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
    assert_eq!(form(&mut app).generator.seed, 42);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        form(&mut app).generator.seed,
        0,
        "Backspace zeroes a typed row"
    );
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
        assert_eq!(
            form.generator.bars, 12,
            "the hidden bars row keeps its seeded value"
        );
        assert!(!form.generator.share_identical);
        assert_eq!(form.generator.bass_final_bar, 9);
        assert_eq!(form.generator.drums_final_bar, 7);
        assert_eq!(
            form.generator.chord, 2,
            "the hidden chord progression stays seeded"
        );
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
    let before = form(&mut app).generator.preset;
    press(&mut app, KeyCode::Right);
    let (preset_id, speed, chord) = {
        let preset_id = form(&mut app)
            .generator
            .preset
            .expect("a preset is applied");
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
    assert_eq!(
        form.generator.chord, chord,
        "the hidden chord progression is written"
    );
    assert_eq!(form.pattern_chord, chord);
    assert_eq!(form.generator.speed, speed);
    let lines = overlay_lines(&mut app);
    assert!(
        rendered_row(&lines, "tempo")
            .unwrap()
            .contains(&speed.to_string()),
        "the visible tempo row shows the preset's speed"
    );
}

/// The value column of the rendered row for `label`, without its padding.
fn shown_value(lines: &[String], label: &str) -> String {
    let padded = format!("{label:<20} ");
    let row = rendered_row(lines, label).unwrap_or_else(|| panic!("the form shows {label}"));
    let row = row.trim_end_matches([' ', '│']);
    row.strip_prefix(&padded)
        .unwrap_or_else(|| panic!("{label} row: {row:?}"))
        .trim_end()
        .to_owned()
}

/// Rename every preset, chord, bass, drum and tone item to a sentinel name
/// carrying its id, so the expected display is known without a lookup.
fn sentinel_names(app: &mut App) {
    let libraries = &mut app.song.as_mut().expect("song").libraries;
    for preset in &mut libraries.presets {
        preset.name = format!("SentinelPreset{}", preset.id);
    }
    for chord in &mut libraries.chords {
        chord.name = format!("SentinelChord{}", chord.id);
    }
    for bass in &mut libraries.bass {
        bass.name = format!("SentinelBass{}", bass.id);
    }
    for drums in &mut libraries.drums {
        drums.name = format!("SentinelDrums{}", drums.id);
    }
    for tone in &mut libraries.tones {
        tone.name = format!("SentinelTone{}", tone.id);
    }
}

#[test]
fn library_rows_show_the_index_and_its_resolved_name() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    sentinel_names(&mut app);
    open_song_target(&mut app);
    let ids = {
        let libraries = &app.song.as_ref().expect("song").libraries;
        let ids = (
            libraries.presets[1].id,
            libraries.chords[1].id,
            libraries.bass[1].id,
            libraries.drums[1].id,
            libraries.tones[1].id,
            libraries.tones[2].id,
        );
        let form = form(&mut app);
        form.generator.preset = Some(ids.0);
        form.generator.chord = ids.1;
        form.generator.bass = ids.2;
        form.generator.drums = ids.3;
        form.generator.melo_tone = ids.4;
        form.generator.sub_tone = ids.5;
        ids
    };
    let lines = overlay_lines(&mut app);
    assert_eq!(
        shown_value(&lines, "preset"),
        format!("{} SentinelPreset{}", ids.0, ids.0)
    );
    assert_eq!(
        shown_value(&lines, "chord progression"),
        format!("{} SentinelChord{}", ids.1, ids.1)
    );
    assert_eq!(
        shown_value(&lines, "bass"),
        format!("{} SentinelBass{}", ids.2, ids.2)
    );
    assert_eq!(
        shown_value(&lines, "drums"),
        format!("{} SentinelDrums{}", ids.3, ids.3)
    );
    assert_eq!(
        shown_value(&lines, "melody tone"),
        format!("{} SentinelTone{}", ids.4, ids.4)
    );
    assert_eq!(
        shown_value(&lines, "sub tone"),
        format!("{} SentinelTone{}", ids.5, ids.5)
    );
}

#[test]
fn pattern_chord_shows_its_name_and_names_follow_cycling() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    sentinel_names(&mut app);
    open_pattern_target(&mut app);
    let chord_id = app.song.as_ref().expect("song").libraries.chords[1].id;
    form(&mut app).pattern_chord = chord_id;
    let lines = overlay_lines(&mut app);
    assert_eq!(
        shown_value(&lines, "pattern chord"),
        format!("{chord_id} SentinelChord{chord_id}")
    );

    // Cycling a row with Right moves its index, and the name follows it.
    select_row(&mut app, Row::Bass);
    let before = form(&mut app).generator.bass;
    press(&mut app, KeyCode::Right);
    let after = form(&mut app).generator.bass;
    assert_ne!(before, after);
    let lines = overlay_lines(&mut app);
    assert_eq!(
        shown_value(&lines, "bass"),
        format!("{after} SentinelBass{after}")
    );

    select_row(&mut app, Row::MeloTone);
    press(&mut app, KeyCode::Right);
    let tone = form(&mut app).generator.melo_tone;
    let lines = overlay_lines(&mut app);
    assert_eq!(
        shown_value(&lines, "melody tone"),
        format!("{tone} SentinelTone{tone}")
    );

    select_row(&mut app, Row::Preset);
    press(&mut app, KeyCode::Right);
    let preset = form(&mut app)
        .generator
        .preset
        .expect("a preset is applied");
    let lines = overlay_lines(&mut app);
    assert_eq!(
        shown_value(&lines, "preset"),
        format!("{preset} SentinelPreset{preset}")
    );
}

#[test]
fn library_rows_show_a_dash_for_an_unresolvable_id() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);
    {
        let form = form(&mut app);
        form.generator.preset = Some(999_999);
        form.generator.chord = 999_999;
        form.generator.bass = 999_999;
        form.generator.drums = 999_999;
        form.generator.melo_tone = 999_999;
        form.generator.sub_tone = 999_999;
    }
    let lines = overlay_lines(&mut app);
    for label in [
        "preset",
        "chord progression",
        "bass",
        "drums",
        "melody tone",
        "sub tone",
    ] {
        assert_eq!(shown_value(&lines, label), "999999 -", "{label}");
    }

    form(&mut app).generator.preset = None;
    let lines = overlay_lines(&mut app);
    assert_eq!(shown_value(&lines, "preset"), "(manual)");
}
