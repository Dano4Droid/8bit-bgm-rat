//! Shared fixtures and formatting helpers for the pattern provenance and
//! pattern-info popup tests.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;

use super::press;
use crate::model::chord::{ChordEntry, ChordMask, ChordSpan};
use crate::ui::screen::Tab;
use crate::ui::test_support::{draw, row_text};

pub(super) fn page_text(buffer: &Buffer) -> String {
    let area = buffer.area;
    (area.y..area.bottom())
        .map(|y| row_text(buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn find_text(buffer: &Buffer, needle: &str) -> Option<(u16, u16)> {
    let area = buffer.area;
    (area.y..area.bottom()).find_map(|y| {
        row_text(buffer, y)
            .find(needle)
            .map(|x| (area.x + x as u16, y))
    })
}

pub(super) fn mask(text: &str) -> ChordMask {
    ChordMask::parse(text).unwrap()
}

/// Open the info popup, read the page, and close it again with `Esc`.
pub(super) fn popup_text(app: &mut crate::ui::App) -> String {
    app.tab = Tab::Song;
    press(app, KeyCode::Char('i'));
    assert!(app.song_info, "the popup opens");
    let text = page_text(&draw(app, 100, 30));
    press(app, KeyCode::Esc);
    assert!(!app.song_info, "Esc closes the popup");
    text
}

pub(super) fn set_progression_entries(app: &mut crate::ui::App, entries: Vec<ChordEntry>) {
    let song = app.song.as_mut().expect("song");
    let chord = song.patterns[0]
        .origin
        .as_ref()
        .expect("generated origin")
        .params
        .chord;
    song.libraries
        .chords
        .iter_mut()
        .find(|progression| progression.id == chord)
        .expect("progression resolves")
        .entries = entries;
    app.mark_edited();
    app.dirty = false;
}

pub(super) fn edit_song(
    app: &mut crate::ui::App,
    edit: impl FnOnce(&mut crate::model::song::Song),
) {
    edit(app.song.as_mut().expect("song"));
    app.mark_edited();
}

pub(super) fn set_pattern_spans(app: &mut crate::ui::App, spans: Vec<ChordSpan>) {
    app.song.as_mut().expect("song").patterns[0].chord_spans = spans;
    app.mark_edited();
    app.dirty = false;
}

pub(super) fn set_origin_entries(app: &mut crate::ui::App, entries: Vec<usize>) {
    app.song.as_mut().expect("song").patterns[0]
        .origin
        .as_mut()
        .expect("generated origin")
        .entries = entries;
    app.mark_edited();
    app.dirty = false;
}

/// The line immediately after the progression line in the popup text.
pub(super) fn line_after_progression(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let progression_at = lines
        .iter()
        .position(|line| line.contains("progression"))
        .expect("progression line");
    lines[progression_at + 1].to_owned()
}

pub(super) fn span(loc: u8) -> ChordSpan {
    ChordSpan::new(loc, ChordMask::parse("200000000000").unwrap())
}
