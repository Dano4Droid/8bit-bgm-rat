//! Ticket 02: `Ctrl+S` seed-freeze toggle in the Regeneration overlay and its
//! routing precedence over global save/save-as.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::regeneration_slot_support::{open_slot_overlay, unique_slot_setup};
use super::regeneration_tracker::{ctrl_e, tracker_on_generated, type_seed};
use super::{app, generated, press, press_with, select_regen_row};
use crate::ui::regeneration::Row;
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;
use crate::ui::test_support::{draw, row_text};

fn ctrl_s(app: &mut crate::ui::App) {
    press_with(app, KeyCode::Char('s'), KeyModifiers::CONTROL);
}

fn frame_lines(app: &mut crate::ui::App) -> Vec<String> {
    let buffer = draw(app, 110, 70);
    (0..70).map(|y| row_text(&buffer, y)).collect()
}

/// The rendered editable value text for a padded field row label, with the
/// blank baseline column trimmed off.
fn shown_value(lines: &[String], label: &str) -> String {
    let padded = format!("{label:<20} ");
    let line = lines
        .iter()
        .find(|line| line.contains(&padded))
        .unwrap_or_else(|| panic!("row {label} is rendered in {lines:?}"));
    let tail = line.split(&padded).nth(1).unwrap_or("");
    tail.trim_end_matches(['│', ' ']).trim().to_owned()
}

fn open_pool_overlay(app: &mut crate::ui::App, id: u64) {
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(id);
    press(app, KeyCode::Char('r'));
    assert!(app.regeneration.is_some(), "r opens the overlay");
}

fn origin_seed(app: &crate::ui::App, id: u64) -> u64 {
    app.song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern")
        .origin
        .as_ref()
        .expect("generated origin")
        .seed
}

#[test]
fn ctrl_s_fills_the_origin_seed_and_a_second_press_clears_it() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    let id = app.song.as_ref().unwrap().patterns[0].id;
    let seed = origin_seed(&app, id);
    open_pool_overlay(&mut app, id);
    assert_eq!(shown_value(&frame_lines(&mut app), "seed"), "(blank)");

    // Ctrl+S works from any selected row, not only the seed row.
    select_regen_row(&mut app, Row::Bass);
    ctrl_s(&mut app);
    let lines = frame_lines(&mut app);
    assert_eq!(shown_value(&lines, "seed"), seed.to_string());
    assert_eq!(shown_value(&lines, "keep seed"), "(seed set)");

    ctrl_s(&mut app);
    let lines = frame_lines(&mut app);
    assert_eq!(shown_value(&lines, "seed"), "(blank)");
    assert_eq!(shown_value(&lines, "keep seed"), "off");
}

#[test]
fn ctrl_s_falls_back_to_the_song_generator_seed_without_an_origin() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    let id = app.song.as_ref().unwrap().patterns[0].id;
    {
        let song = app.song.as_mut().unwrap();
        song.generator.seed = 123_456_789_012_345_678;
        let pattern = song
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .unwrap();
        pattern.origin = None;
    }
    open_pool_overlay(&mut app, id);
    ctrl_s(&mut app);
    assert_eq!(
        shown_value(&frame_lines(&mut app), "seed"),
        "123456789012345678"
    );
    ctrl_s(&mut app);
    assert_eq!(shown_value(&frame_lines(&mut app), "seed"), "(blank)");
}

#[test]
fn a_typed_different_seed_is_replaced_first_and_cleared_second() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    let id = app.song.as_ref().unwrap().patterns[0].id;
    let seed = origin_seed(&app, id);
    let typed = if seed == 12345 { "54321" } else { "12345" };
    open_pool_overlay(&mut app, id);
    type_seed(&mut app, typed);
    assert_eq!(shown_value(&frame_lines(&mut app), "seed"), typed);

    ctrl_s(&mut app);
    assert_eq!(
        shown_value(&frame_lines(&mut app), "seed"),
        seed.to_string()
    );
    ctrl_s(&mut app);
    assert_eq!(shown_value(&frame_lines(&mut app), "seed"), "(blank)");
}

#[test]
fn ctrl_s_works_from_the_tracker_and_esc_or_close_retains_the_filled_seed() {
    let (_directory, mut app, _log) = app();
    let id = tracker_on_generated(&mut app);
    let seed = origin_seed(&app, id);
    ctrl_e(&mut app);
    ctrl_s(&mut app);
    assert_eq!(
        shown_value(&frame_lines(&mut app), "seed"),
        seed.to_string()
    );
    press(&mut app, KeyCode::Esc);
    assert_eq!(
        app.tracker_regeneration
            .as_ref()
            .expect("Esc retains the tracker form")
            .form
            .seed_text,
        seed.to_string()
    );

    ctrl_e(&mut app);
    assert_eq!(
        shown_value(&frame_lines(&mut app), "seed"),
        seed.to_string()
    );
    select_regen_row(&mut app, Row::Close);
    press(&mut app, KeyCode::Enter);
    assert!(app.regeneration.is_none());
    assert_eq!(
        app.tracker_regeneration
            .as_ref()
            .expect("Close retains the tracker form")
            .form
            .seed_text,
        seed.to_string()
    );
}

#[test]
fn ctrl_s_works_for_arrangement_slot_targets_and_ignores_a_stale_target() {
    let (_directory, mut app, _log) = app();
    let source = unique_slot_setup(&mut app);
    let seed = origin_seed(&app, source);
    open_slot_overlay(&mut app, 0);
    ctrl_s(&mut app);
    assert_eq!(
        shown_value(&frame_lines(&mut app), "seed"),
        seed.to_string()
    );
    ctrl_s(&mut app);
    assert_eq!(shown_value(&frame_lines(&mut app), "seed"), "(blank)");

    // Removing the captured slot makes the target stale: no existing seed.
    app.song.as_mut().unwrap().arrangement.clear();
    ctrl_s(&mut app);
    assert_eq!(shown_value(&frame_lines(&mut app), "seed"), "(blank)");
}

#[test]
fn ctrl_s_filled_seed_matches_typing_the_same_digits_for_preview_and_commit() {
    let (_directory, mut filled_app, _log) = app();
    generated(&mut filled_app);
    let id = filled_app.song.as_ref().unwrap().patterns[0].id;
    let seed = origin_seed(&filled_app, id);
    open_pool_overlay(&mut filled_app, id);
    ctrl_s(&mut filled_app);

    let (_directory, mut typed_app, _log) = app();
    generated(&mut typed_app);
    open_pool_overlay(&mut typed_app, id);
    type_seed(&mut typed_app, &seed.to_string());

    assert_eq!(
        frame_lines(&mut filled_app),
        frame_lines(&mut typed_app),
        "Ctrl+S-filled form renders identically to the typed seed"
    );

    for app in [&mut filled_app, &mut typed_app] {
        select_regen_row(app, Row::PreviewCandidate);
        press(app, KeyCode::Enter);
        assert!(
            app.regeneration
                .as_ref()
                .unwrap()
                .result
                .as_ref()
                .unwrap()
                .header
                .contains(&format!("Preview — seed {seed}")),
            "preview uses the explicit seed"
        );
    }
    assert_eq!(
        frame_lines(&mut filled_app),
        frame_lines(&mut typed_app),
        "preview frame matches the typed seed"
    );

    for app in [&mut filled_app, &mut typed_app] {
        select_regen_row(app, Row::CommitRegeneration);
        press(app, KeyCode::Enter);
    }
    assert_eq!(
        frame_lines(&mut filled_app),
        frame_lines(&mut typed_app),
        "commit frame matches the typed seed"
    );
    assert_eq!(filled_app.song, typed_app.song);
    assert_eq!(filled_app.undo.len(), typed_app.undo.len());
    assert_eq!(filled_app.is_dirty(), typed_app.is_dirty());
    assert_eq!(origin_seed(&filled_app, id), seed);
}

#[test]
fn ctrl_s_clears_stale_preview_and_error_feedback() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    let id = app.song.as_ref().unwrap().patterns[0].id;
    let seed = origin_seed(&app, id);
    open_pool_overlay(&mut app, id);

    select_regen_row(&mut app, Row::PreviewCandidate);
    press(&mut app, KeyCode::Enter);
    assert!(app.regeneration.as_ref().unwrap().result.is_some());
    assert!(frame_lines(&mut app).join("\n").contains("Preview — seed"));
    ctrl_s(&mut app);
    assert!(
        app.regeneration.as_ref().unwrap().result.is_none(),
        "Ctrl+S clears the stale preview result"
    );
    assert_eq!(
        shown_value(&frame_lines(&mut app), "seed"),
        seed.to_string()
    );
    ctrl_s(&mut app);
    assert_eq!(shown_value(&frame_lines(&mut app), "seed"), "(blank)");

    // Duplicate freeze tokens raise an inline error on preview; Ctrl+S clears it.
    select_regen_row(&mut app, Row::FreezeMelody);
    press(&mut app, KeyCode::Enter);
    select_regen_row(&mut app, Row::FreezeChannel1);
    press(&mut app, KeyCode::Enter);
    select_regen_row(&mut app, Row::PreviewCandidate);
    press(&mut app, KeyCode::Enter);
    assert!(app.regeneration.as_ref().unwrap().error.is_some());
    ctrl_s(&mut app);
    let state = app.regeneration.as_ref().unwrap();
    assert!(state.error.is_none(), "Ctrl+S clears the stale error");
    assert!(state.result.is_none());
    assert_eq!(
        shown_value(&frame_lines(&mut app), "seed"),
        seed.to_string()
    );
}

#[test]
fn plain_ctrl_s_in_the_overlay_never_saves_prompts_or_dirties() {
    {
        let (directory, mut app, _log) = app();
        generated(&mut app);
        let id = app.song.as_ref().unwrap().patterns[0].id;
        let song_before = app.song.clone();
        let undo = app.undo.len();
        app.dirty = false;
        open_pool_overlay(&mut app, id);

        ctrl_s(&mut app);
        assert!(app.dialog.is_none(), "no Save As prompt from Ctrl+S");
        assert!(app.filename.is_none());
        assert!(!app.is_dirty(), "Ctrl+S does not dirty the song");
        assert_eq!(app.song, song_before);
        assert_eq!(app.undo.len(), undo);
        assert_eq!(
            std::fs::read_dir(directory.path())
                .expect("temp dir readable")
                .count(),
            0,
            "no file was written"
        );
    }

    // With a bound file, global save would write the unsaved in-memory edit;
    // the overlay toggle must leave the file and dirty state untouched.
    let (directory, mut app, _log) = app();
    generated(&mut app);
    assert!(app.save_to("saved", None), "song saves first");
    let path = directory.path().join("saved.bgmrat");
    let bytes = std::fs::read(&path).expect("saved file");
    app.song.as_mut().unwrap().patterns[0].name = "changed".to_owned();
    app.mark_edited();
    assert!(app.is_dirty());
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(app.song.as_ref().unwrap().patterns[0].id);
    press(&mut app, KeyCode::Char('r'));
    assert!(app.regeneration.is_some());
    ctrl_s(&mut app);
    assert!(app.dialog.is_none());
    assert_eq!(std::fs::read(&path).expect("file still there"), bytes);
    assert!(app.is_dirty(), "global save did not clear dirty");
    assert_ne!(shown_value(&frame_lines(&mut app), "seed"), "(blank)");
}

#[test]
fn other_save_encodings_keep_the_global_save_and_save_as_path_in_the_overlay() {
    for (code, modifiers) in [
        (
            KeyCode::Char('s'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        ),
        (
            KeyCode::Char('S'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        ),
        (KeyCode::Char('S'), KeyModifiers::CONTROL),
    ] {
        let (_directory, mut app, _log) = app();
        generated(&mut app);
        let id = app.song.as_ref().unwrap().patterns[0].id;
        open_pool_overlay(&mut app, id);
        press_with(&mut app, code, modifiers);
        assert!(
            app.dialog.is_some(),
            "{code:?} {modifiers:?} keeps the global save/Save As path"
        );
        assert_eq!(
            shown_value(&frame_lines(&mut app), "seed"),
            "(blank)",
            "{code:?} {modifiers:?} does not toggle the seed"
        );
    }
}
