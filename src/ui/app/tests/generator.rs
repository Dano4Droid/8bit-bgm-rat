//! Seam 19: the generator overlay form, Generate song and Generate pattern wiring.

use ratatui::crossterm::event::KeyCode;

use super::{activate, app, form, open_pattern_target, open_song_target, press, select_row};
use crate::model::layout::Layout;
use crate::model::note::SONG_SPEEDS;
use crate::ui::generator::{GeneratorTarget, Row};
use crate::ui::test_support::{draw, row_text};
#[test]
fn overlay_rows_cycle_toggle_and_type_by_their_kind() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);

    // Enumerated: the tempo row cycles the source's raw speed list.
    select_row(&mut app, Row::Tempo);
    let before = form(&mut app).speed;
    press(&mut app, KeyCode::Right);
    let after = form(&mut app).speed;
    assert_ne!(before, after);
    assert!(SONG_SPEEDS.contains(&after));
    assert_eq!(
        form(&mut app).preset,
        None,
        "a manual edit drops the preset"
    );

    // Boolean: both arrows and Enter toggle it.
    select_row(&mut app, Row::ShareIdentical);
    assert!(form(&mut app).share_identical);
    press(&mut app, KeyCode::Left);
    assert!(!form(&mut app).share_identical);
    press(&mut app, KeyCode::Enter);
    assert!(form(&mut app).share_identical);

    // Typed: digits accumulate with the numstock clamp.
    select_row(&mut app, Row::Seed);
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Char('4'));
    press(&mut app, KeyCode::Char('2'));
    assert_eq!(form(&mut app).seed, 42);
    for _ in 0..25 {
        press(&mut app, KeyCode::Char('9'));
    }
    assert_eq!(form(&mut app).seed, u64::MAX);

    select_row(&mut app, Row::Bars);
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Char('9'));
    press(&mut app, KeyCode::Char('9'));
    assert_eq!(form(&mut app).bars, 99);
    press(&mut app, KeyCode::Char('9'));
    assert_eq!(form(&mut app).bars, 256, "digits clamp to the row maximum");
    press(&mut app, KeyCode::Backspace);
    assert_eq!(form(&mut app).bars, 0, "Backspace zeroes a typed row");

    // Only seed and bars accept digits: typing on an enumerated row does nothing.
    select_row(&mut app, Row::Tempo);
    let speed = form(&mut app).speed;
    let bars = form(&mut app).bars;
    press(&mut app, KeyCode::Char('7'));
    assert_eq!(form(&mut app).speed, speed);
    assert_eq!(form(&mut app).bars, bars);

    // A boolean that a preset carries also counts as a manual edit.
    select_row(&mut app, Row::Preset);
    press(&mut app, KeyCode::Right);
    assert!(form(&mut app).preset.is_some());
    select_row(&mut app, Row::Use16);
    press(&mut app, KeyCode::Left);
    assert_eq!(form(&mut app).preset, None);

    // With keep notes off, transpose only stages a generation parameter.
    select_row(&mut app, Row::KeepNotes);
    press(&mut app, KeyCode::Left);
    assert!(!form(&mut app).keep_notes);
    select_row(&mut app, Row::Transpose);
    for _ in 0..5 {
        press(&mut app, KeyCode::Left);
    }
    assert_eq!(form(&mut app).transpose, -5);
    select_row(&mut app, Row::Layout);
    let layout = form(&mut app).layout;
    press(&mut app, KeyCode::Right);
    assert_ne!(form(&mut app).layout, layout);
    assert!(Layout::ALL.contains(&form(&mut app).layout));
}

#[test]
fn zeroed_bars_blocks_only_generate_song_with_the_named_error() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);
    select_row(&mut app, Row::Bars);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(form(&mut app).bars, 0);

    // Generate pattern always makes one bar, so a zeroed bars row never blocks it.
    if let Some(state) = app.generator.as_mut() {
        state.target = GeneratorTarget::Pattern;
    }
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
        form.bars = 0;
        form.speed = 192;
        form.layout = Layout::DRUMS;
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
fn generate_song_writes_the_whole_form_and_the_whole_play_range() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);
    {
        let form = form(&mut app);
        form.bars = 3;
        form.speed = 276;
        form.chord = 5;
        form.bass = 2;
        form.layout = Layout::REVERB;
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
