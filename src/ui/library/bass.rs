//! The Bass sub-page: name and the basic/final 16-degree rows.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::super::app::App;
use super::super::mouse::MouseAction;
use super::super::operations::{OperationOutput, OperationRequest, execute};
use super::grid;
use super::rows::Page;
use super::view;
use super::{LibraryState, preview};
use crate::model::bass::{BASS_DEGREE_MAX, BassPattern, BassRow, PATTERN_CELLS};

fn selected<'a>(app: &'a App, state: &LibraryState) -> Option<&'a BassPattern> {
    app.library().bass.get(state.item)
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
        view::field_line(state, 0, "name", &name),
        Line::from("  1 = fifth  2 = root+octave  3 = fifth+octave  4 = root+2 octaves"),
    ];
    frame.render_widget(Paragraph::new(lines), area);
    app.mouse.push(
        Rect::new(area.x, area.y, area.width, 1),
        MouseAction::LibraryField(0),
    );

    let playhead = preview::playhead(app, Page::Bass, state.item, state.row);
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
    let Some(current) = selected(app, state) else {
        return;
    };
    if row_of(current, row)[column] == value {
        return;
    }
    let id = current.id;
    match execute(
        app,
        OperationRequest::SetBassCell {
            id,
            final_row: row == 2,
            column,
            value,
        },
    ) {
        Ok(OperationOutput::BassCellSet { changed, .. }) => {
            if changed {
                state.error = None;
                state.snapshot_taken = false;
                preview::reload(app, state);
            }
        }
        Ok(_) => {}
        Err(error) => state.error = Some(error.message()),
    }
}

fn copy_basic_to_final(app: &mut App, state: &mut LibraryState) {
    let Some(pattern) = selected(app, state) else {
        return;
    };
    if pattern.basic == pattern.final_row {
        return;
    }
    let id = pattern.id;
    if let Ok(OperationOutput::BassBasicCopied { changed, .. }) =
        execute(app, OperationRequest::CopyBassBasicToFinal { id })
        && changed
    {
        state.error = None;
    }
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
