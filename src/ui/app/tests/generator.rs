//! Seam 19: the generator overlay's keys, Generate wiring and the keep-notes transpose.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, press, press_with};
use crate::model::ids::PatternId;
use crate::model::layout::Layout;
use crate::model::note::{LaneNote, SONG_SPEEDS};
use crate::model::step::Lane;
use crate::ui::App;
use crate::ui::generator::{GeneratorTarget, Row};
use crate::ui::screen::Tab;

fn row_index(row: Row) -> usize {
    Row::FIELDS
        .iter()
        .chain(Row::ACTIONS.iter())
        .position(|candidate| *candidate == row)
        .expect("row is registered")
}

fn select_row(app: &mut App, row: Row) {
    if let Some(state) = app.generator.as_mut() {
        state.row = row_index(row);
    }
}

fn open_song_target(app: &mut App) {
    app.tab = Tab::Song;
    press(app, KeyCode::Char('g'));
    assert!(app.generator.is_some(), "G opens the generator overlay");
}

fn open_pattern_target(app: &mut App) {
    crate::ui::generator::open(app, GeneratorTarget::Pattern);
}

fn activate(app: &mut App, row: Row) {
    select_row(app, row);
    press(app, KeyCode::Enter);
}

fn form(app: &mut App) -> &mut crate::ui::generator::GeneratorForm {
    &mut app.generator.as_mut().expect("overlay open").form
}

fn set_pitch(app: &mut App, id: PatternId, step: usize, lane: Lane, pitch: u8) {
    let song = app.song.as_mut().expect("song");
    let pattern = song
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern");
    pattern.steps[step].lane_mut(lane).note = LaneNote::Pitch(pitch);
}

fn pitch(app: &App, id: PatternId, step: usize, lane: Lane) -> LaneNote {
    let song = app.song.as_ref().expect("song");
    song.pattern(id).expect("pattern").steps[step]
        .lane(lane)
        .note
}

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

#[test]
fn the_transpose_row_shifts_the_whole_arrangement_in_place() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);
    activate(&mut app, Row::GenerateSong);
    let ids: Vec<PatternId> = app.song.as_ref().unwrap().arrangement.clone();
    let first = *ids.first().unwrap();
    for id in &ids {
        set_pitch(&mut app, *id, 0, Lane::Melody, 30);
    }
    assert!(app.generator.is_none());
    open_song_target(&mut app);
    select_row(&mut app, Row::Transpose);
    press(&mut app, KeyCode::Right);
    assert_eq!(
        pitch(&app, first, 0, Lane::Melody),
        LaneNote::Pitch(30),
        "the arrow stages the value without shifting"
    );
    press(&mut app, KeyCode::Enter);

    let song = app.song.as_ref().unwrap();
    assert_eq!(song.generator.transpose, 1);
    assert_eq!(pitch(&app, first, 0, Lane::Melody), LaneNote::Pitch(31));
    for pattern in &song.patterns {
        assert_eq!(pattern.origin.as_ref().unwrap().params.transpose, 1);
    }
    assert_eq!(form(&mut app).transpose, 1);
}

#[test]
fn transpose_refuses_and_keeps_the_previous_value_when_a_pitch_would_leave_the_range() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().unwrap();
    app.song.as_mut().unwrap().arrangement = vec![id];
    set_pitch(&mut app, id, 0, Lane::Melody, 59);

    open_song_target(&mut app);
    select_row(&mut app, Row::Transpose);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Enter);

    let state = app.generator.as_ref().unwrap();
    assert_eq!(state.form.transpose, 0, "the staged value reverts");
    assert!(
        state
            .error
            .as_deref()
            .is_some_and(|error| error.contains("0..59")),
        "{:?}",
        state.error
    );
    let song = app.song.as_ref().unwrap();
    assert_eq!(song.generator.transpose, 0, "the previous value is kept");
    assert_eq!(pitch(&app, id, 0, Lane::Melody), LaneNote::Pitch(59));
}

#[test]
fn pattern_target_transpose_shifts_only_the_selected_pool_pattern() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let selected = app.selected_pool().unwrap();
    set_pitch(&mut app, selected, 0, Lane::Melody, 30);
    app.new_empty_pattern();
    let other = app.selected_pool().unwrap();
    set_pitch(&mut app, other, 0, Lane::Melody, 40);
    open_pattern_target(&mut app);
    // Select the first pattern as the overlay's target.
    app.pool_selection = Some(selected);
    select_row(&mut app, Row::Transpose);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Enter);

    assert_eq!(pitch(&app, selected, 0, Lane::Melody), LaneNote::Pitch(31));
    assert_eq!(pitch(&app, other, 0, Lane::Melody), LaneNote::Pitch(40));
    assert_eq!(app.song.as_ref().unwrap().generator.transpose, 1);
}

#[test]
fn a_song_transpose_with_no_patterns_still_stores_the_value() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);
    select_row(&mut app, Row::Transpose);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Enter);

    let state = app.generator.as_ref().unwrap();
    assert!(state.error.is_none(), "{:?}", state.error);
    assert_eq!(state.form.transpose, 1);
    assert_eq!(app.song.as_ref().unwrap().generator.transpose, 1);
}

#[test]
fn a_transpose_refused_while_leaving_its_row_keeps_its_message() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().unwrap();
    app.song.as_mut().unwrap().arrangement = vec![id];
    set_pitch(&mut app, id, 0, Lane::Melody, 59);

    open_song_target(&mut app);
    select_row(&mut app, Row::Transpose);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Down);

    let state = app.generator.as_ref().unwrap();
    assert_eq!(state.form.transpose, 0);
    assert!(
        state
            .error
            .as_deref()
            .is_some_and(|error| error.contains("0..59")),
        "{:?}",
        state.error
    );
}

#[test]
fn the_overlay_ctrl_r_regenerates_the_selected_pattern() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_pattern_target(&mut app);
    activate(&mut app, Row::GeneratePattern);
    let id = app.selected_pool().unwrap();
    let before = app
        .song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .origin
        .as_ref()
        .unwrap()
        .seed;

    open_pattern_target(&mut app);
    form(&mut app).melo_density = 4;
    form(&mut app).melo_lowest_note = 30;
    press_with(&mut app, KeyCode::Char('r'), KeyModifiers::CONTROL);
    let origin = app
        .song
        .as_ref()
        .unwrap()
        .pattern(id)
        .unwrap()
        .origin
        .as_ref()
        .unwrap();
    assert_eq!(
        origin.seed,
        before.wrapping_add(1),
        "Ctrl+R rerolls the seed"
    );
    assert_eq!(origin.params.melo_density, 4, "the form overrides density");
    assert_eq!(origin.params.melo_lowest_note, 30);
}
