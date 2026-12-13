//! The Rhythms sub-page: name and the 16-step three-way onset grid.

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
use crate::model::rhythm::{RHYTHM_STEPS, Rhythm, RhythmCell};

fn selected<'a>(app: &'a App, state: &LibraryState) -> Option<&'a Rhythm> {
    app.library().rhythms.get(state.item)
}

fn selected_mut<'a>(app: &'a mut App, state: &LibraryState) -> Option<&'a mut Rhythm> {
    edit::library_mut(app)?.rhythms.get_mut(state.item)
}

pub(super) fn draw_editor(app: &mut App, state: &LibraryState, frame: &mut Frame, area: Rect) {
    let Some(rhythm) = selected(app, state).cloned() else {
        frame.render_widget(Paragraph::new("no rhythms"), area);
        return;
    };
    let name = state
        .name_field
        .as_ref()
        .map_or_else(|| rhythm.name.clone(), |field| field.value());
    let lines = vec![
        field_line(state, 0, "name", &name),
        Line::from("  0 = onset  · = hold  - = rest"),
    ];
    frame.render_widget(Paragraph::new(lines), area);
    app.mouse.push(
        Rect::new(area.x, area.y, area.width, 1),
        MouseAction::LibraryField(0),
    );

    let cells: Vec<String> = rhythm
        .steps
        .iter()
        .map(|cell| grid::rhythm_cell(*cell))
        .collect();
    let playhead = preview::playhead(app, Page::Rhythms, state.item, state.row);
    grid::draw_row(
        app,
        frame,
        area,
        area.y + 2,
        1,
        "steps",
        &cells,
        (state.row == 1).then_some(state.column),
        (state.row == 1).then_some(playhead).flatten(),
    );

    let hint_y = area.y + 3;
    if hint_y < area.bottom() {
        let hint = state
            .error
            .clone()
            .unwrap_or_else(|| "0 onset  -/R rest  Space/Backspace hold  P preview".to_owned());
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
            KeyCode::Down | KeyCode::Enter => {
                state.row = 1;
                true
            }
            _ => false,
        },
        1 => grid_key(app, state, key),
        _ => false,
    }
}

fn grid_key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Up => {
            preview::stop(app);
            state.row = 0;
            true
        }
        KeyCode::Left => {
            state.column = (state.column + RHYTHM_STEPS - 1) % RHYTHM_STEPS;
            true
        }
        KeyCode::Right => {
            state.column = (state.column + 1) % RHYTHM_STEPS;
            true
        }
        KeyCode::Home => {
            state.column = 0;
            true
        }
        KeyCode::End => {
            state.column = RHYTHM_STEPS - 1;
            true
        }
        KeyCode::Char('0') => {
            write_and_advance(app, state, RhythmCell::Onset);
            true
        }
        KeyCode::Char('-') | KeyCode::Char('r') | KeyCode::Char('R') => {
            write_and_advance(app, state, RhythmCell::Rest);
            true
        }
        KeyCode::Char(' ') => {
            write_and_advance(app, state, RhythmCell::Hold);
            true
        }
        KeyCode::Backspace => {
            write(app, state, RhythmCell::Hold);
            state.column = state.column.saturating_sub(1);
            true
        }
        _ => false,
    }
}

pub(super) fn control_key(_app: &mut App, _state: &mut LibraryState, _key: KeyEvent) -> bool {
    false
}

fn write_and_advance(app: &mut App, state: &mut LibraryState, value: RhythmCell) {
    write(app, state, value);
    state.column = (state.column + 1).min(RHYTHM_STEPS - 1);
}

fn write(app: &mut App, state: &mut LibraryState, value: RhythmCell) {
    let column = state.column;
    let Some(rhythm) = selected_mut(app, state) else {
        return;
    };
    if rhythm.steps[column] == value {
        return;
    }
    rhythm.steps[column] = value;
    edit::snapshot(app);
    app.mark_edited();
    state.error = None;
}

pub(super) fn cycle_cell(app: &mut App, state: &mut LibraryState) {
    let Some(rhythm) = selected(app, state) else {
        return;
    };
    let next = match rhythm.steps[state.column] {
        RhythmCell::Hold => RhythmCell::Onset,
        RhythmCell::Onset => RhythmCell::Rest,
        RhythmCell::Rest => RhythmCell::Hold,
    };
    write(app, state, next);
}

pub(super) fn clear_cell(app: &mut App, state: &mut LibraryState) {
    write(app, state, RhythmCell::Hold);
}

pub(super) fn add(app: &mut App, state: &mut LibraryState) {
    let builtin_len = app.builtin.rhythms.len();
    let (name, id) = {
        let library = app.library();
        (
            edit::unused_number(
                library.rhythms.iter().map(|rhythm| rhythm.name.as_str()),
                "Rhythm ",
            ),
            edit::next_id(library.rhythms.iter().map(|rhythm| rhythm.id), builtin_len),
        )
    };
    let Some(library) = edit::library_mut(app) else {
        return;
    };
    library.rhythms.push(Rhythm {
        id,
        name: format!("Rhythm {name}"),
        steps: [RhythmCell::Hold; RHYTHM_STEPS],
    });
    let index = library.rhythms.len() - 1;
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
    let builtin_len = app.builtin.rhythms.len();
    let Some(source) = app.library().rhythms.get(state.item).cloned() else {
        return;
    };
    let id = edit::next_id(
        app.library().rhythms.iter().map(|rhythm| rhythm.id),
        builtin_len,
    );
    let mut copy = source;
    copy.id = id;
    copy.name = format!("{} copy", copy.name);
    let Some(library) = edit::library_mut(app) else {
        return;
    };
    library.rhythms.push(copy);
    let index = library.rhythms.len() - 1;
    edit::snapshot(app);
    app.mark_edited();
    state.item = index;
    state.row = 1;
    state.snapshot_taken = false;
    edit::leave_name_row(state);
    state.error = None;
}
