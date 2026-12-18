//! Shared fixtures for ticket 05 arrangement-slot overlay tests.

use ratatui::crossterm::event::KeyCode;

use super::{generated, press, select_regen_row};
use crate::model::ids::PatternId;
use crate::ui::regeneration::{RegenerationResult, Row};
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;
use crate::ui::test_support::{Call, CallLog, draw, row_text};

pub(super) fn frame(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 100, 70);
    (0..70)
        .map(|y| row_text(&buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn clean_baseline(app: &mut crate::ui::App) {
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
}

fn copy_as_sibling(app: &mut crate::ui::App, source: PatternId) -> PatternId {
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(source);
    press(app, KeyCode::Char('c'));
    app.pool_selection.expect("copy is selected")
}

pub(super) fn unique_slot_setup(app: &mut crate::ui::App) -> PatternId {
    generated(app);
    app.tab = Tab::Song;
    let source = app.song.as_ref().unwrap().patterns[0].id;
    {
        let song = app.song.as_mut().unwrap();
        song.arrangement = vec![source];
        song.playback.play_start = 0;
        song.playback.play_end = 0;
    }
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = 0;
    clean_baseline(app);
    source
}

pub(super) fn shared_slot_setup(app: &mut crate::ui::App) -> (PatternId, PatternId) {
    generated(app);
    app.tab = Tab::Song;
    let source = app.song.as_ref().unwrap().patterns[0].id;
    let sibling = copy_as_sibling(app, source);
    assert_ne!(source, sibling);
    {
        let song = app.song.as_mut().unwrap();
        song.arrangement = vec![source, sibling, source];
        song.playback.play_start = 0;
        song.playback.play_end = 2;
    }
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = 0;
    clean_baseline(app);
    (source, sibling)
}

pub(super) fn open_slot_overlay(app: &mut crate::ui::App, slot: usize) {
    app.tab = Tab::Song;
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = slot;
    press(app, KeyCode::Char('r'));
    assert!(app.regeneration.is_some(), "r opens the slot overlay");
}

pub(super) fn typed_seed(app: &mut crate::ui::App, digits: &str) {
    select_regen_row(app, Row::Seed);
    for ch in digits.chars() {
        press(app, KeyCode::Char(ch));
    }
}

pub(super) fn preview(app: &mut crate::ui::App) -> RegenerationResult {
    select_regen_row(app, Row::PreviewCandidate);
    press(app, KeyCode::Enter);
    app.regeneration
        .as_ref()
        .unwrap()
        .result
        .clone()
        .expect("preview result")
}

pub(super) fn commit(app: &mut crate::ui::App) -> RegenerationResult {
    select_regen_row(app, Row::CommitRegeneration);
    press(app, KeyCode::Enter);
    app.regeneration
        .as_ref()
        .unwrap()
        .result
        .clone()
        .expect("commit result")
}

pub(super) fn candidate_lines(result: &RegenerationResult) -> Vec<String> {
    let pitches = if result.candidate.melody_pitches.is_empty() {
        "none".to_owned()
    } else {
        result
            .candidate
            .melody_pitches
            .iter()
            .map(|pitch| pitch.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    let warnings = if result.candidate.warnings.is_empty() {
        "none".to_owned()
    } else {
        result.candidate.warnings.join("; ")
    };
    vec![
        format!(
            "melody {} onsets  pitches {}",
            result.candidate.melody_onsets, pitches
        ),
        format!("bass {} onsets", result.candidate.bass_onsets),
        format!("sub {} onsets", result.candidate.sub_onsets),
        format!("drums {} onsets", result.candidate.drum_onsets),
        format!("warnings: {warnings}"),
    ]
}

pub(super) fn stops(log: &CallLog) -> usize {
    log.borrow()
        .iter()
        .filter(|call| matches!(call, Call::Stop))
        .count()
}

pub(super) fn find_text(buffer: &ratatui::buffer::Buffer, needle: &str) -> Option<(u16, u16)> {
    let area = buffer.area;
    for y in area.y..area.y + area.height {
        let row = row_text(buffer, y);
        if let Some(index) = row.find(needle) {
            return Some((area.x + index as u16, y));
        }
    }
    None
}
