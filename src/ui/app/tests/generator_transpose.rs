//! Seam 19: the keep-notes transpose, its refusals and pattern regeneration.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{
    activate, app, form, open_pattern_target, open_song_target, pitch, press, press_with,
    select_row, set_pitch,
};
use crate::model::ids::PatternId;
use crate::model::note::LaneNote;
use crate::model::step::Lane;
use crate::ui::generator::Row;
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
    assert_eq!(form(&mut app).generator.transpose, 1);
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
    assert_eq!(
        state.form.generator.transpose, 0,
        "the staged value reverts"
    );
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
    assert_eq!(state.form.generator.transpose, 1);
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
    assert_eq!(state.form.generator.transpose, 0);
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
    form(&mut app).generator.melo_density = 4;
    form(&mut app).generator.melo_lowest_note = 30;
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
