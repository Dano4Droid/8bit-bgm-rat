//! Seam 19: the generator overlay form, Generate song and Generate pattern wiring.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{
    activate, app, form, generated, open_pattern_target, open_song_target, press, press_with,
    select_row, set_pitch,
};
use crate::model::ids::PatternId;
use crate::model::layout::Layout;
use crate::model::note::SONG_SPEEDS;
use crate::model::step::Lane;
use crate::ui::generator::Row;
use crate::ui::test_support::{draw, row_text};

/// The stored provenance entries of the song's first pool pattern.
fn origin_entries(app: &crate::ui::App) -> Vec<usize> {
    app.song.as_ref().unwrap().patterns[0]
        .origin
        .as_ref()
        .unwrap()
        .entries
        .clone()
}

/// Generate one pattern with `entry` selected in the Pattern-target form.
fn generated_one_pattern(app: &mut crate::ui::App, entry: usize) -> PatternId {
    app.new_song();
    open_pattern_target(app);
    form(app).pattern_entry = entry;
    activate(app, Row::GeneratePattern);
    app.selected_pool().expect("the new pattern is selected")
}

/// Run Regenerate, Regenerate same seed and Rebuild accompaniment from the
/// pattern form, asserting each action ran (one undo snapshot each) and left
/// the stored entries equal to `expected`.
fn regenerate_rebuild_keep_entries(app: &mut crate::ui::App, id: PatternId, expected: &[usize]) {
    open_pattern_target(app);
    let mut undo = app.undo.len();
    press_with(app, KeyCode::Char('r'), KeyModifiers::CONTROL);
    undo += 1;
    assert_eq!(app.undo.len(), undo, "Regenerate ran");
    assert_eq!(origin_entries(app).as_slice(), expected);

    press_with(
        app,
        KeyCode::Char('R'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    undo += 1;
    assert_eq!(app.undo.len(), undo, "Regenerate same seed ran");
    assert_eq!(origin_entries(app).as_slice(), expected);

    set_pitch(app, id, 0, Lane::Melody, 30);
    press_with(app, KeyCode::Char('b'), KeyModifiers::CONTROL);
    undo += 1;
    assert_eq!(app.undo.len(), undo, "Rebuild accompaniment ran");
    assert_eq!(origin_entries(app).as_slice(), expected);
}

#[test]
fn overlay_rows_cycle_toggle_and_type_by_their_kind() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);

    // Enumerated: the tempo row cycles the source's raw speed list.
    select_row(&mut app, Row::Tempo);
    let before = form(&mut app).generator.speed;
    press(&mut app, KeyCode::Right);
    let after = form(&mut app).generator.speed;
    assert_ne!(before, after);
    assert!(SONG_SPEEDS.contains(&after));
    assert_eq!(
        form(&mut app).generator.preset,
        None,
        "a manual edit drops the preset"
    );

    // Boolean: both arrows and Enter toggle it.
    select_row(&mut app, Row::ShareIdentical);
    assert!(form(&mut app).generator.share_identical);
    press(&mut app, KeyCode::Left);
    assert!(!form(&mut app).generator.share_identical);
    press(&mut app, KeyCode::Enter);
    assert!(form(&mut app).generator.share_identical);

    // Typed: digits accumulate with the numstock clamp.
    select_row(&mut app, Row::Seed);
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Char('4'));
    press(&mut app, KeyCode::Char('2'));
    assert_eq!(form(&mut app).generator.seed, 42);
    for _ in 0..25 {
        press(&mut app, KeyCode::Char('9'));
    }
    assert_eq!(form(&mut app).generator.seed, u64::MAX);

    select_row(&mut app, Row::Bars);
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Char('9'));
    press(&mut app, KeyCode::Char('9'));
    assert_eq!(form(&mut app).generator.bars, 99);
    press(&mut app, KeyCode::Char('9'));
    assert_eq!(
        form(&mut app).generator.bars,
        256,
        "digits clamp to the row maximum"
    );
    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        form(&mut app).generator.bars,
        0,
        "Backspace zeroes a typed row"
    );

    // Only seed and bars accept digits: typing on an enumerated row does nothing.
    select_row(&mut app, Row::Tempo);
    let speed = form(&mut app).generator.speed;
    let bars = form(&mut app).generator.bars;
    press(&mut app, KeyCode::Char('7'));
    assert_eq!(form(&mut app).generator.speed, speed);
    assert_eq!(form(&mut app).generator.bars, bars);

    // A boolean that a preset carries also counts as a manual edit.
    select_row(&mut app, Row::Preset);
    press(&mut app, KeyCode::Right);
    assert!(form(&mut app).generator.preset.is_some());
    select_row(&mut app, Row::Use16);
    press(&mut app, KeyCode::Left);
    assert_eq!(form(&mut app).generator.preset, None);

    // With keep notes off, transpose only stages a generation parameter.
    select_row(&mut app, Row::KeepNotes);
    press(&mut app, KeyCode::Left);
    assert!(!form(&mut app).keep_notes);
    select_row(&mut app, Row::Transpose);
    for _ in 0..5 {
        press(&mut app, KeyCode::Left);
    }
    assert_eq!(form(&mut app).generator.transpose, -5);
    select_row(&mut app, Row::Layout);
    let layout = form(&mut app).generator.layout;
    press(&mut app, KeyCode::Right);
    assert_ne!(form(&mut app).generator.layout, layout);
    assert!(Layout::ALL.contains(&form(&mut app).generator.layout));
}

#[test]
fn zeroed_bars_blocks_only_generate_song_with_the_named_error() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);
    select_row(&mut app, Row::Bars);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(form(&mut app).generator.bars, 0);

    // Generate pattern always makes one bar, so a zeroed bars never blocks it.
    open_pattern_target(&mut app);
    form(&mut app).generator.bars = 0;
    activate(&mut app, Row::GeneratePattern);
    let song = app.song.as_ref().unwrap();
    assert_eq!(song.patterns.len(), 1, "Generate pattern ignored bars");
    assert_eq!(song.generator.bars, 8, "the song default is untouched");

    // Generate song refuses with the named range error until digits restore bars.
    open_song_target(&mut app);
    select_row(&mut app, Row::Bars);
    press(&mut app, KeyCode::Backspace);
    activate(&mut app, Row::GenerateSong);
    let state = app.generator.as_ref().unwrap();
    let expected = crate::generator::GeneratorError::Bars(0).to_string();
    assert_eq!(state.error.as_deref(), Some(expected.as_str()));

    select_row(&mut app, Row::Bars);
    press(&mut app, KeyCode::Char('4'));
    activate(&mut app, Row::GenerateSong);
    assert!(app.dialog.is_some(), "a non-empty pool confirms first");
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    let song = app.song.as_ref().unwrap();
    assert_eq!(song.arrangement.len(), 4, "four bars generated");
    assert_eq!(song.playback.play_end, 3);
    assert_eq!(song.generator.bars, 4);
    assert!(!song.patterns.is_empty());
}

#[test]
fn generate_pattern_writes_only_the_new_definition_and_its_origin() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_pattern_target(&mut app);
    {
        let form = form(&mut app);
        form.pattern_chord = 1;
        form.pattern_entry = 0;
        form.generator.bars = 0;
        form.generator.speed = 192;
        form.generator.layout = Layout::DRUMS;
    }
    let defaults = app.song.as_ref().unwrap().generator.clone();
    activate(&mut app, Row::GeneratePattern);

    let song = app.song.as_ref().unwrap();
    assert_eq!(song.patterns.len(), 1);
    let pattern = &song.patterns[0];
    assert!(
        pattern.origin.is_some(),
        "the new pattern carries its origin"
    );
    assert_eq!(pattern.origin.as_ref().unwrap().params.chord, 1);
    assert_eq!(pattern.origin.as_ref().unwrap().params.speed, 192);
    assert_eq!(pattern.layout, Some(Layout::DRUMS));
    assert!(!pattern.chord_spans.is_empty());
    assert_eq!(song.arrangement, vec![pattern.id], "one reference added");
    assert_eq!(
        song.generator, defaults,
        "Generate pattern leaves the song defaults alone"
    );
    assert!(app.generator.is_none(), "the overlay returns to Song");
    assert_eq!(app.selected_pool(), Some(pattern.id));
}

#[test]
fn generate_pattern_stores_the_entry_selected_in_the_form() {
    let (_directory, mut app, _log) = app();
    generated_one_pattern(&mut app, 2);
    assert_eq!(
        origin_entries(&app),
        vec![2],
        "exactly the form-selected entry, zero-based"
    );
}

#[test]
fn regenerate_and_rebuild_preserve_the_stored_entries() {
    let (_directory, mut app, _log) = app();
    let id = generated_one_pattern(&mut app, 2);
    // A multi-entry list cannot come from the one-bar form; storing one
    // directly proves the actions below carry the whole list forward.
    app.song.as_mut().unwrap().patterns[0]
        .origin
        .as_mut()
        .unwrap()
        .entries = vec![0, 2];

    regenerate_rebuild_keep_entries(&mut app, id, &[0, 2]);
}

#[test]
fn regenerate_and_rebuild_keep_empty_entries_empty() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    // Whole-song generation records entries now; clear them to model a
    // legacy pattern whose provenance is unknown.
    app.song.as_mut().unwrap().patterns[0]
        .origin
        .as_mut()
        .unwrap()
        .entries = Vec::new();
    assert_eq!(origin_entries(&app), Vec::<usize>::new(), "starts unknown");
    let id = app.song.as_ref().unwrap().patterns[0].id;
    app.pool_selection = Some(id);

    regenerate_rebuild_keep_entries(&mut app, id, &[]);
}

#[test]
fn stored_entries_survive_save_and_reload() {
    let (_directory, mut app, _log) = app();
    generated_one_pattern(&mut app, 2);
    assert_eq!(origin_entries(&app), vec![2]);

    assert!(app.save_to("EntrySong", None));
    app.open_song_name("EntrySong");
    assert_eq!(origin_entries(&app), vec![2], "entries round-trip on disk");
}

#[test]
fn generate_song_writes_the_whole_form_and_the_whole_play_range() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);
    {
        let form = form(&mut app);
        form.generator.bars = 3;
        form.generator.speed = 276;
        form.generator.chord = 5;
        form.generator.bass = 2;
        form.generator.layout = Layout::REVERB;
    }
    activate(&mut app, Row::GenerateSong);
    assert!(app.generator.is_none(), "the overlay closes on success");

    let song = app.song.as_ref().unwrap();
    let generator = &song.generator;
    assert_eq!(generator.bars, 3);
    assert_eq!(generator.speed, 276);
    assert_eq!(generator.chord, 5);
    assert_eq!(generator.bass, 2);
    assert_eq!(generator.layout, Layout::REVERB);
    assert!(SONG_SPEEDS.contains(&generator.speed), "valid source speed");
    assert_eq!(song.playback.play_start, 0);
    assert_eq!(
        song.playback.play_end,
        song.arrangement.len().saturating_sub(1)
    );
}

#[test]
fn final_bar_rows_type_clamp_zero_and_render_never() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);

    // A new song starts at the defaults, and the rows render after their neighbours.
    assert_eq!(form(&mut app).generator.bass_final_bar, 8);
    assert_eq!(form(&mut app).generator.drums_final_bar, 4);
    assert!(form(&mut app).generator.preset.is_some());
    let buffer = draw(&mut app, 100, 60);
    let lines: Vec<String> = (0..60).map(|y| row_text(&buffer, y)).collect();
    assert!(
        lines
            .iter()
            .any(|line| line.contains("bass final bar") && line.contains('8')),
        "bass final bar row renders its default"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.contains("drums final bar") && line.contains('4')),
        "drums final bar row renders its default"
    );

    // Typing accumulates like bars, drops the preset shortcut and clamps to 256.
    select_row(&mut app, Row::BassFinalBar);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        form(&mut app).generator.preset,
        None,
        "editing drops the preset shortcut"
    );
    press(&mut app, KeyCode::Char('1'));
    press(&mut app, KeyCode::Char('2'));
    assert_eq!(form(&mut app).generator.bass_final_bar, 12);
    for _ in 0..3 {
        press(&mut app, KeyCode::Char('9'));
    }
    assert_eq!(
        form(&mut app).generator.bass_final_bar,
        256,
        "digits clamp to the maximum"
    );

    // Left, Right and Enter are no-ops on a final-bar row.
    select_row(&mut app, Row::DrumsFinalBar);
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Char('6'));
    assert_eq!(form(&mut app).generator.drums_final_bar, 6);
    select_row(&mut app, Row::BassFinalBar);
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Char('1'));
    press(&mut app, KeyCode::Char('2'));
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Enter);
    assert_eq!(form(&mut app).generator.bass_final_bar, 12);
    assert_eq!(form(&mut app).generator.drums_final_bar, 6);
    assert!(
        app.generator.is_some(),
        "Enter on a final-bar row runs nothing"
    );

    // Applying a preset leaves both start bars unchanged.
    select_row(&mut app, Row::Preset);
    press(&mut app, KeyCode::Right);
    assert!(form(&mut app).generator.preset.is_some());
    assert_eq!(form(&mut app).generator.bass_final_bar, 12);
    assert_eq!(form(&mut app).generator.drums_final_bar, 6);

    // Zero renders as `never`.
    select_row(&mut app, Row::BassFinalBar);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(form(&mut app).generator.bass_final_bar, 0);
    let buffer = draw(&mut app, 100, 60);
    let lines: Vec<String> = (0..60).map(|y| row_text(&buffer, y)).collect();
    assert!(
        lines
            .iter()
            .any(|line| line.contains("bass final bar") && line.contains("never")),
        "a zeroed final bar renders as never: {lines:?}"
    );
}
