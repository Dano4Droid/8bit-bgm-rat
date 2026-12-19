//! Shell, page and input tests, split by seam.

mod behaviour;
mod chat;
mod chat_history;
mod chat_history_files;
mod chat_operation_summaries;
mod chat_operation_summaries_files;
mod chat_runner;
mod chat_save_as_carry;
mod chat_save_as_carry_edges;
mod chat_session;
mod chat_session_box;
mod chat_session_box_send;
mod chat_session_disabled;
mod chat_session_disabled_gating;
mod chat_session_lifecycle;
mod chat_session_lifecycle_reset;
mod chat_session_lifecycle_summaries;
mod derived_analysis_cache;
mod derived_analysis_invalidation;
mod derived_analysis_runtime;
mod derived_analysis_support;
mod derived_duration_cache;
mod derived_duration_invalidation;
mod derived_duration_runtime;
mod derived_duration_support;
mod derived_rows_cache;
mod derived_rows_edits_invalidation;
mod derived_rows_lifecycle_invalidation;
mod derived_rows_runtime;
mod derived_rows_support;
mod effective_tempo;
mod files_actions;
mod files_manage;
mod files_open_failures;
mod files_open_switch;
mod files_refresh;
mod files_table;
mod generator;
mod generator_preset_mapping;
mod generator_target_navigation;
mod generator_target_rows;
mod generator_transpose;
mod help;
mod help_input;
mod help_library;
mod help_overlays;
mod help_sfx;
mod input;
mod library;
mod library_chords;
mod library_preview;
mod library_subtabs;
mod library_templates;
mod pages;
mod paste;
mod regen_playback;
mod regeneration_actions;
mod regeneration_baseline;
mod regeneration_baseline_slot;
mod regeneration_feedback;
mod regeneration_keymap;
mod regeneration_mapping;
mod regeneration_overlay;
mod regeneration_seed_toggle;
mod regeneration_slot;
mod regeneration_slot_stale;
mod regeneration_slot_support;
mod regeneration_tracker;
mod regeneration_tracker_keys;
mod regeneration_tracker_lifecycle;
mod sfx_command;
mod sfx_editor;
mod sfx_export;
mod sfx_focus;
mod sfx_grid;
mod sfx_grid_edit;
mod sfx_history;
mod sfx_layout;
mod sfx_lifecycle;
mod sfx_mode;
mod sfx_playback;
mod sfx_tempo;
mod shell_render;
mod song;
mod song_bpm;
mod song_info;
mod song_info_entries;
mod song_info_rows;
mod song_info_support;
mod song_loop;
mod song_regen_rows;
mod song_rename;
mod song_replace;
mod song_warnings;
mod song_warnings_lifecycle;
mod song_warnings_popup;
mod song_warnings_support;
mod status_duration;
mod tab_key_routing;
mod tab_navigation;
mod tracker;
mod tracker_spans;
mod tracker_spans_focus;
mod tracker_spans_ops;
mod tracker_spans_visibility;
mod tracker_step_zero;
mod tracker_transport;

use std::path::Path;

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use tempfile::TempDir;

use super::App;
pub use crate::ui::test_support::paste;
use crate::ui::test_support::{CallLog, MmlHandle, PositionHandle, RecordingAudio, draw, row_text};

/// A temp-directory app with a recording backend.
pub fn app() -> (TempDir, App, CallLog) {
    let directory = tempfile::tempdir().expect("temp dir");
    let (audio, log) = RecordingAudio::new();
    let app = App::new(Box::new(audio), directory.path());
    (directory, app, log)
}

/// A temp-directory app whose fake playhead a test can place at any slot/step.
pub fn app_with_position() -> (TempDir, App, CallLog, PositionHandle) {
    let directory = tempfile::tempdir().expect("temp dir");
    let (audio, log) = RecordingAudio::new();
    let position = audio.position_handle();
    let app = App::new(Box::new(audio), directory.path());
    (directory, app, log, position)
}

/// A temp-directory app whose fake MML elapsed handle a test can drive.
pub fn app_with_mml() -> (TempDir, App, CallLog, MmlHandle) {
    let directory = tempfile::tempdir().expect("temp dir");
    let (audio, log) = RecordingAudio::new();
    let handle = audio.mml_handle();
    let app = App::new(Box::new(audio), directory.path());
    (directory, app, log, handle)
}

pub fn press(app: &mut App, code: KeyCode) {
    app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
}

pub fn press_with(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
    app.handle_key(KeyEvent::new(code, modifiers));
}

/// Enter SFX mode through the user-facing Files New SFX path and assert the
/// Neutral entry focus.
pub fn enter_sfx_neutral(app: &mut App) {
    app.set_tab(crate::ui::screen::Tab::Files);
    press(app, KeyCode::Char('N'));
    assert!(app.sfx.is_some(), "SFX mode is active");
    assert_eq!(app.tab(), crate::ui::screen::Tab::Sfx);
    assert_eq!(
        app.sfx_ui.focus,
        crate::ui::sfx::SfxFocus::Neutral,
        "SFX entries start in Neutral focus"
    );
}

/// Rescan both Files groups and select the row of `kind` named `name`.
pub fn select_file_row(app: &mut App, kind: crate::ui::files::FileKind, name: &str) {
    crate::ui::files::refresh(app);
    app.file_selection = app
        .files
        .iter()
        .position(|row| row.kind == kind && row.name == name)
        .unwrap_or_else(|| panic!("Files row {kind:?} {name} missing"));
}

/// Enter SFX mode and Tab into the MML text pane, the starting point for
/// tests that type MML immediately.
pub fn enter_sfx(app: &mut App) {
    enter_sfx_neutral(app);
    press(app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, crate::ui::sfx::SfxFocus::Text);
}

/// Click the center of a tab label in the current rendered tab row.
pub fn click_tab_label(app: &mut App, label: &str) {
    let buffer = draw(app, 120, 30);
    let tabs = row_text(&buffer, 1);
    let x = tabs
        .find(&format!(" {label} "))
        .unwrap_or_else(|| panic!("tab {label} in {tabs}")) as u16
        + 1;
    click(app, x, 1);
}

/// Find a rendered substring and click its first cell.
pub fn click_text(app: &mut App, needle: &str) {
    let buffer = draw(app, 120, 30);
    for y in 0..30 {
        let row = row_text(&buffer, y);
        if let Some(x) = row.find(needle) {
            click(app, x as u16 + 1, y);
            return;
        }
    }
    panic!("{needle} not found in rendered frame");
}

/// Open help with `?` and draw once so the renderer stores the page count.
pub fn open_help(app: &mut App, width: u16, height: u16) -> ratatui::buffer::Buffer {
    press(app, KeyCode::Char('?'));
    assert!(app.help_open, "? opens help");
    draw(app, width, height)
}

/// Every shell row of every help page, walking Down to the last page.
pub fn walked_help_rows(app: &mut App, width: u16, height: u16) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    loop {
        let buffer = draw(app, width, height);
        rows.extend((0..height).map(|y| row_text(&buffer, y)));
        if app.help_page + 1 >= app.help_page_count {
            return rows;
        }
        press(app, KeyCode::Down);
    }
}

pub fn click(app: &mut App, column: u16, row: u16) {
    app.handle_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    });
}

pub fn wheel(app: &mut App, column: u16, row: u16, down: bool) {
    app.handle_mouse(MouseEvent {
        kind: if down {
            MouseEventKind::ScrollDown
        } else {
            MouseEventKind::ScrollUp
        },
        column,
        row,
        modifiers: KeyModifiers::NONE,
    });
}

/// Type a string into the open text dialog, then commit with Enter.
pub fn type_text(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
    press(app, KeyCode::Enter);
}

/// Apply a full preset generation to the open app, as Generate song would.
pub fn generated(app: &mut App) {
    app.new_song();
    // A fresh song draws a random seed; pin it so generation-based tests do
    // not flip between warning-bearing and clean candidates across runs.
    app.song
        .as_mut()
        .expect("a new song is open")
        .generator
        .seed = 42;
    let song = app.song.as_ref().expect("a new song is open");
    let generated =
        crate::generator::generate_song(&song.generator, &song.libraries).expect("generates");
    let speed = generated.timing.speed;
    app.apply_generated_song(generated.patterns, generated.arrangement, speed);
}

/// Save a fresh built-in song under `name` in `directory`.
pub fn seed_song(directory: &Path, name: &str) {
    let (audio, _) = RecordingAudio::new();
    let mut app = App::new(Box::new(audio), directory);
    app.new_song();
    assert!(app.save_to(name, None));
}

/// Save a valid SFX under `name` in the workspace's `sfx/` folder.
pub fn seed_sfx(directory: &Path, name: &str) {
    let mut service = crate::sfx::SfxService::new(directory);
    service
        .set_voice_text(0, "c4".to_owned())
        .expect("valid SFX voice");
    service.save_as(name, true).expect("save SFX");
}

/// Replace a prefilled text field's value, then commit.
pub fn retype(app: &mut App, text: &str) {
    press(app, KeyCode::Home);
    for _ in 0..20 {
        press(app, KeyCode::Delete);
    }
    type_text(app, text);
}

/// Open the tracker on a fresh one-pattern, one-slot song and return the pattern id.
pub fn open_tracker(app: &mut App) -> u64 {
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().expect("a pool pattern exists");
    app.song.as_mut().unwrap().arrangement = vec![id];
    app.song.as_mut().unwrap().playback.play_start = 0;
    app.song.as_mut().unwrap().playback.play_end = 0;
    app.mark_edited();
    app.tab = crate::ui::screen::Tab::Song;
    app.song_focus = crate::ui::song::SongPane::Pool;
    app.pool_selection = Some(id);
    press(app, KeyCode::Enter);
    assert!(app.tracker.is_some(), "tracker opens from the pool");
    app.undo.clear();
    app.redo.clear();
    id
}

/// Read one lane cell of a pattern.
pub fn lane(
    app: &App,
    id: u64,
    step: usize,
    lane: crate::model::step::Lane,
) -> crate::model::step::LaneStep {
    app.song.as_ref().unwrap().pattern(id).unwrap().steps[step]
        .lane(lane)
        .to_owned()
}

/// Move the open Regeneration overlay cursor to a row.
pub fn select_regen_row(app: &mut App, row: crate::ui::regeneration::Row) {
    let index = app
        .regeneration
        .as_ref()
        .expect("regeneration overlay open")
        .rows()
        .iter()
        .position(|candidate| *candidate == row)
        .expect("row is visible in the open overlay");
    app.regeneration.as_mut().expect("overlay open").row = index;
}

/// The overlay row's index in the open form's visible list.
pub fn row_index(app: &App, row: crate::ui::generator::Row) -> usize {
    let state = app.generator.as_ref().expect("overlay open");
    state
        .rows()
        .iter()
        .position(|candidate| *candidate == row)
        .expect("row is visible in the open form")
}

/// Move the overlay cursor to a row.
pub fn select_row(app: &mut App, row: crate::ui::generator::Row) {
    let row = row_index(app, row);
    if let Some(state) = app.generator.as_mut() {
        state.row = row;
    }
}

/// Open the generator overlay from the Song page (`G`).
pub fn open_song_target(app: &mut App) {
    app.tab = crate::ui::screen::Tab::Song;
    press(app, KeyCode::Char('g'));
    assert!(app.generator.is_some(), "G opens the generator overlay");
}

/// Open the generator overlay targeting the selected pattern.
pub fn open_pattern_target(app: &mut App) {
    crate::ui::generator::open(app, crate::ui::generator::GeneratorTarget::Pattern);
}

/// Activate a form or action row.
pub fn activate(app: &mut App, row: crate::ui::generator::Row) {
    select_row(app, row);
    press(app, KeyCode::Enter);
}

/// The open overlay's form.
pub fn form(app: &mut App) -> &mut crate::ui::generator::GeneratorForm {
    &mut app.generator.as_mut().expect("overlay open").form
}

/// Overwrite one lane cell's note.
pub fn set_pitch(app: &mut App, id: u64, step: usize, lane: crate::model::step::Lane, pitch: u8) {
    use crate::model::note::LaneNote;
    let song = app.song.as_mut().expect("song");
    let pattern = song
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern");
    pattern.steps[step].lane_mut(lane).note = LaneNote::Pitch(pitch);
}

/// Read one lane cell's note.
pub fn pitch(
    app: &App,
    id: u64,
    step: usize,
    lane: crate::model::step::Lane,
) -> crate::model::note::LaneNote {
    let song = app.song.as_ref().expect("song");
    song.pattern(id).expect("pattern").steps[step]
        .lane(lane)
        .note
}
