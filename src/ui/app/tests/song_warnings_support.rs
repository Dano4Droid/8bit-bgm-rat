//! Song warnings (ticket 03): shared fixtures and helpers for the
//! warnings test files — a clean-song fixture, page text and the `w` press.
//! The tests themselves live in [`super::song_warnings`] (row/header/status
//! surfaces), [`super::song_warnings_popup`] (the popup) and
//! [`super::song_warnings_lifecycle`] (the latest-generation lifecycle).

use ratatui::crossterm::event::KeyCode;

use super::{app, press};
use crate::model::note::LaneNote;
use crate::ui::test_support::{draw, row_text};

/// The whole content area's text, blank lines included.
pub(super) fn page_text(app: &mut crate::ui::App, width: u16, height: u16) -> String {
    let buffer = draw(app, width, height);
    (2..buffer.area.bottom())
        .map(|y| row_text(&buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Press `w`, the popup's open key.
pub(super) fn press_w(app: &mut crate::ui::App) {
    press(app, KeyCode::Char('w'));
}

/// A fresh song with one pool pattern in one slot, a genuinely clean melody
/// (eight onsets over four pitches spread past step 4, so no analysis rule
/// fires) and clean undo state.
pub(super) fn warnings_app() -> (tempfile::TempDir, crate::ui::App) {
    let (directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().expect("a pool pattern exists");
    let song = app.song.as_mut().expect("open song");
    // Regeneration falls back to the song generator when the hand-made
    // pattern has no origin; pin it so candidate warnings are deterministic.
    song.generator.seed = 42;
    song.arrangement = vec![id];
    set_melody(&mut app, &[36, 40, 43, 47, 36, 40, 43, 47]);
    app.mark_edited();
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    (directory, app)
}

/// Overwrite the melody lane: `notes` fills steps 0.. from step 0; the rest
/// of the lane reads hold.
pub(super) fn set_melody(app: &mut crate::ui::App, notes: &[u8]) {
    let song = app.song.as_mut().expect("song");
    let id = song.arrangement[0];
    let pattern = song.patterns.iter_mut().find(|p| p.id == id).expect("p");
    for (step, note) in notes.iter().enumerate() {
        pattern.steps[step].melody.note = LaneNote::Pitch(*note);
    }
}
