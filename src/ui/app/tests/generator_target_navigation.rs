//! Generator overlay navigation and shortcuts scoped by target: the cursor
//! wraps on the visible rows only, and the Ctrl shortcuts keep working from
//! either form.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::generator_target_rows::{overlay_lines, row_content};
use super::{
    activate, app, open_pattern_target, open_song_target, pitch, press, press_with, set_pitch,
};
use crate::model::ids::PatternId;
use crate::model::note::LaneNote;
use crate::model::step::Lane;
use crate::ui::App;
use crate::ui::generator::{GeneratorTarget, Row};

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

#[test]
fn ctrl_shortcuts_still_work_from_the_pattern_form() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let id = pattern_ready_to_rebuild(&mut app);

    open_pattern_target(&mut app);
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
    press_with(
        &mut app,
        KeyCode::Char('r'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    assert_eq!(
        app.undo.len(),
        4,
        "lowercase Shift-reported Ctrl+Shift+R regenerates too"
    );
    assert!(app.generator.is_some(), "the overlay stays open");
}

#[test]
fn g_opens_the_song_form_and_shift_g_opens_the_pattern_form() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.tab = crate::ui::screen::Tab::Song;
    let target = |app: &App| app.generator.as_ref().map(|state| state.target);

    press(&mut app, KeyCode::Char('g'));
    assert_eq!(
        target(&app),
        Some(GeneratorTarget::Song),
        "plain g opens the whole-song form"
    );
    press(&mut app, KeyCode::Esc);
    assert!(app.generator.is_none());

    for (code, modifiers) in [
        (KeyCode::Char('G'), KeyModifiers::SHIFT),
        (KeyCode::Char('G'), KeyModifiers::NONE),
        (KeyCode::Char('g'), KeyModifiers::SHIFT),
    ] {
        press_with(&mut app, code, modifiers);
        assert_eq!(
            target(&app),
            Some(GeneratorTarget::Pattern),
            "Shift+G reports as {code:?} with {modifiers:?} and opens the pattern form"
        );
        press(&mut app, KeyCode::Esc);
        assert!(app.generator.is_none());
    }

    press_with(&mut app, KeyCode::Char('g'), KeyModifiers::CONTROL);
    assert!(app.generator.is_none(), "Ctrl+G opens neither form");
    assert!(app.dialog.is_none(), "Ctrl+G on the Song page does nothing");
    assert!(
        app.song.as_ref().unwrap().patterns.is_empty(),
        "Ctrl+G on the Song page generates nothing"
    );
    press_with(
        &mut app,
        KeyCode::Char('G'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    assert!(app.generator.is_none(), "Ctrl+Shift+G opens neither form");
    assert!(
        app.dialog.is_none(),
        "Ctrl+Shift+G on the Song page does nothing"
    );
}

#[test]
fn ctrl_g_on_the_song_form_runs_generate_song_without_moving_the_cursor() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_song_target(&mut app);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    assert_eq!(selected_label(&overlay_lines(&mut app)), "bars");
    let row_before = app.generator.as_ref().unwrap().row;

    // Zeroed bars: same inline refusal as Enter on Generate song, cursor unmoved.
    press(&mut app, KeyCode::Backspace);
    press_with(&mut app, KeyCode::Char('g'), KeyModifiers::CONTROL);
    let state = app.generator.as_ref().expect("the overlay stays open");
    assert_eq!(state.row, row_before, "Ctrl+G did not move the cursor");
    let expected = crate::generator::GeneratorError::Bars(0).to_string();
    assert_eq!(state.error.as_deref(), Some(expected.as_str()));
    assert!(app.dialog.is_none());
    assert!(app.song.as_ref().unwrap().patterns.is_empty());

    // Empty pool: generates immediately and closes, from the bars row.
    press(&mut app, KeyCode::Char('4'));
    press_with(&mut app, KeyCode::Char('g'), KeyModifiers::CONTROL);
    assert!(
        app.generator.is_none(),
        "the empty pool generated and closed"
    );
    let song = app.song.as_ref().unwrap();
    assert_eq!(song.arrangement.len(), 4, "four bars generated");
    assert!(!song.patterns.is_empty());

    // Non-empty pool: same confirmation as Enter, cursor unmoved.
    open_song_target(&mut app);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    assert_eq!(selected_label(&overlay_lines(&mut app)), "bars");
    let row_before = app.generator.as_ref().unwrap().row;
    press_with(&mut app, KeyCode::Char('g'), KeyModifiers::CONTROL);
    assert!(app.dialog.is_some(), "a non-empty pool confirms first");
    let state = app.generator.as_ref().expect("the overlay stays open");
    assert_eq!(state.row, row_before, "Ctrl+G did not move the cursor");
    assert_eq!(selected_label(&overlay_lines(&mut app)), "bars");
}

#[test]
fn ctrl_g_on_the_pattern_form_runs_generate_pattern_without_moving_the_cursor() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    open_pattern_target(&mut app);
    press(&mut app, KeyCode::Down);
    assert_eq!(
        selected_label(&overlay_lines(&mut app)),
        "seed",
        "the cursor is on a field row, not the Generate pattern action"
    );

    press_with(&mut app, KeyCode::Char('g'), KeyModifiers::CONTROL);
    assert!(
        app.generator.is_none(),
        "Generate pattern closes the overlay on success"
    );
    let song = app.song.as_ref().unwrap();
    assert_eq!(song.patterns.len(), 1, "one pattern was generated");
    assert_eq!(song.arrangement.len(), 1, "the pattern is referenced");
    assert!(song.patterns[0].origin.is_some());
}
