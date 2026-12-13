//! The Bass sub-page: name and the basic/final 16-degree rows.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::super::app::App;
use super::super::mouse::MouseAction;
use super::edit;
use super::grid;
use super::rows::Page;
use super::{LibraryState, preview};
use crate::model::bass::{BASS_DEGREE_MAX, BassPattern, BassRow, PATTERN_CELLS};

fn selected<'a>(app: &'a App, state: &LibraryState) -> Option<&'a BassPattern> {
    app.library().bass.get(state.item)
}

fn selected_mut<'a>(app: &'a mut App, state: &LibraryState) -> Option<&'a mut BassPattern> {
    edit::library_mut(app)?.bass.get_mut(state.item)
}

fn row_of(pattern: &BassPattern, row: usize) -> BassRow {
    if row == 2 {
        pattern.final_row
    } else {
        pattern.basic
    }
}

pub(super) fn draw_editor(app: &mut App, state: &LibraryState, frame: &mut Frame, area: Rect) {
    let Some(pattern) = selected(app, state).cloned() else {
        frame.render_widget(Paragraph::new("no bass patterns"), area);
        return;
    };
    let name = state
        .name_field
        .as_ref()
        .map_or_else(|| pattern.name.clone(), |field| field.value());
    let lines = vec![
        field_line(state, 0, "name", &name),
        Line::from("  1 = fifth  2 = root+octave  3 = fifth+octave  4 = root+2 octaves"),
    ];
    frame.render_widget(Paragraph::new(lines), area);
    app.mouse.push(
        Rect::new(area.x, area.y, area.width, 1),
        MouseAction::LibraryField(0),
    );

    let playhead = preview::playhead(app, Page::Bass, state.item, state.row);
    let cursor = (state.row == 1 || state.row == 2).then_some(state.column);
    for (row, label) in [(1usize, "basic"), (2usize, "final")] {
        let cells: Vec<String> = row_of(&pattern, row)
            .iter()
            .map(|cell| grid::bass_cell(*cell))
            .collect();
        let y = area.y + 1 + row as u16;
        grid::draw_row(
            app,
            frame,
            area,
            y,
            row,
            label,
            &cells,
            (state.row == row).then_some(state.column),
            (state.row == row).then_some(playhead).flatten(),
        );
        let _ = cursor;
        let _ = y;
    }

    let hint_y = area.y + 4;
    if hint_y < area.bottom() {
        let hint = state
            .error
            .clone()
            .unwrap_or_else(|| "1-4 degree  0 rest  Space/Backspace hold  P preview".to_owned());
        let style = if state.error.is_some() {
            Style::default().add_modifier(Modifier::BOLD)
        } else {
            Style::default().add_modifier(Modifier::DIM)
        };
        frame.render_widget(
            Paragraph::new(Line::from(hint).style(style)),
            Rect::new(area.x, hint_y, area.width, 1),
        );
    }
}

fn field_line(state: &LibraryState, row: usize, label: &str, value: &str) -> Line<'static> {
    let marker = if state.row == row { ">" } else { " " };
    let line = Line::from(format!("{marker} {label:<9} {value}"));
    if state.row == row {
        line.style(Style::default().add_modifier(Modifier::REVERSED))
    } else {
        line
    }
}

pub(super) fn key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    match state.row {
        0 => match key.code {
            KeyCode::Down => {
                state.row = 1;
                true
            }
            KeyCode::Up => {
                state.row = 2;
                true
            }
            _ => false,
        },
        1 | 2 => grid_key(app, state, key),
        _ => false,
    }
}

fn grid_key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Up | KeyCode::Down => {
            preview::stop(app);
            state.row = if state.row == 1 { 2 } else { 1 };
            true
        }
        KeyCode::Left => {
            state.column = (state.column + PATTERN_CELLS - 1) % PATTERN_CELLS;
            true
        }
        KeyCode::Right => {
            state.column = (state.column + 1) % PATTERN_CELLS;
            true
        }
        KeyCode::Home => {
            state.column = 0;
            true
        }
        KeyCode::End => {
            state.column = PATTERN_CELLS - 1;
            true
        }
        KeyCode::Char(character) if character.is_ascii_digit() => {
            match character.to_digit(10) {
                Some(0) => write_and_advance(app, state, Some(0)),
                Some(digit @ 1..=4) => write_and_advance(app, state, Some(digit as u8)),
                _ => {}
            }
            true
        }
        KeyCode::Char(' ') => {
            write_and_advance(app, state, None);
            true
        }
        KeyCode::Backspace => {
            write(app, state, None);
            state.column = state.column.saturating_sub(1);
            true
        }
        KeyCode::Char('r') | KeyCode::Char('R') | KeyCode::Char('-') => true,
        _ => false,
    }
}

pub(super) fn control_key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    if key.code == KeyCode::Char('c') || key.code == KeyCode::Char('C') {
        copy_basic_to_final(app, state);
        return true;
    }
    false
}

fn write_and_advance(app: &mut App, state: &mut LibraryState, value: Option<u8>) {
    write(app, state, value);
    state.column = (state.column + 1).min(PATTERN_CELLS - 1);
}

fn write(app: &mut App, state: &mut LibraryState, value: Option<u8>) {
    let row = state.row;
    let column = state.column;
    let Some(pattern) = selected_mut(app, state) else {
        return;
    };
    let target = if row == 2 {
        &mut pattern.final_row
    } else {
        &mut pattern.basic
    };
    if target[column] == value {
        return;
    }
    target[column] = value;
    edit::snapshot(app);
    app.mark_edited();
    state.error = None;
    state.snapshot_taken = false;
}

fn copy_basic_to_final(app: &mut App, state: &mut LibraryState) {
    let Some(pattern) = selected_mut(app, state) else {
        return;
    };
    if pattern.basic == pattern.final_row {
        return;
    }
    pattern.final_row = pattern.basic;
    edit::snapshot(app);
    app.mark_edited();
    state.error = None;
}

pub(super) fn cycle_cell(app: &mut App, state: &mut LibraryState) {
    let Some(pattern) = selected(app, state) else {
        return;
    };
    let current = row_of(pattern, state.row)[state.column];
    let next = match current {
        None => Some(1),
        Some(0) => None,
        Some(degree) if degree >= BASS_DEGREE_MAX => Some(0),
        Some(degree) => Some(degree + 1),
    };
    write(app, state, next);
}

pub(super) fn clear_cell(app: &mut App, state: &mut LibraryState) {
    write(app, state, None);
}

pub(super) fn add(app: &mut App, state: &mut LibraryState) {
    let builtin_len = app.builtin.bass.len();
    let (name, id) = {
        let library = app.library();
        (
            edit::unused_number(
                library.bass.iter().map(|pattern| pattern.name.as_str()),
                "Bass ",
            ),
            edit::next_id(library.bass.iter().map(|pattern| pattern.id), builtin_len),
        )
    };
    let Some(library) = edit::library_mut(app) else {
        return;
    };
    library.bass.push(BassPattern {
        id,
        name: format!("Bass {name}"),
        basic: [None; PATTERN_CELLS],
        final_row: [None; PATTERN_CELLS],
    });
    let index = library.bass.len() - 1;
    edit::snapshot(app);
    app.mark_edited();
    state.item = index;
    state.row = 1;
    state.column = 0;
    state.snapshot_taken = false;
    edit::leave_name_row(state);
    state.error = None;
}

pub(super) fn copy(app: &mut App, state: &mut LibraryState) {
    let builtin_len = app.builtin.bass.len();
    let Some(source) = app.library().bass.get(state.item).cloned() else {
        return;
    };
    let id = edit::next_id(
        app.library().bass.iter().map(|pattern| pattern.id),
        builtin_len,
    );
    let mut copy = source;
    copy.id = id;
    copy.name = format!("{} copy", copy.name);
    let Some(library) = edit::library_mut(app) else {
        return;
    };
    library.bass.push(copy);
    let index = library.bass.len() - 1;
    edit::snapshot(app);
    app.mark_edited();
    state.item = index;
    state.row = 1;
    state.snapshot_taken = false;
    edit::leave_name_row(state);
    state.error = None;
}
