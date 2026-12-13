//! The Drums sub-page: name, basic/final hex rows, instrument legend and audition.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::super::app::App;
use super::super::drums_grid::{self, DrumsKey, Reduced};
use super::super::mouse::MouseAction;
use super::edit;
use super::grid;
use super::rows::Page;
use super::view;
use super::{LibraryState, preview};
use crate::model::drum::{DRUM_CELLS, DrumPattern, DrumRow};
use crate::model::note::DrumKey;

fn selected<'a>(app: &'a App, state: &LibraryState) -> Option<&'a DrumPattern> {
    app.library().drums.get(state.item)
}

fn selected_mut<'a>(app: &'a mut App, state: &LibraryState) -> Option<&'a mut DrumPattern> {
    edit::library_mut(app)?.drums.get_mut(state.item)
}

fn row_of(pattern: &DrumPattern, row: usize) -> DrumRow {
    if row == 2 {
        pattern.final_row
    } else {
        pattern.basic
    }
}

pub(super) fn draw_editor(app: &mut App, state: &LibraryState, frame: &mut Frame, area: Rect) {
    let Some(pattern) = selected(app, state).cloned() else {
        frame.render_widget(Paragraph::new("no drum patterns"), area);
        return;
    };
    let name = state
        .name_field
        .as_ref()
        .map_or_else(|| pattern.name.clone(), |field| field.value());
    let mut lines = Vec::new();
    lines.push(view::field_line(state, 0, "name", &name));

    let cursor_key = row_of(&pattern, state.row)
        .get(state.column)
        .copied()
        .flatten();
    let library = app.library();
    let mut spans = vec![Span::raw("  instruments ")];
    let mut instruments: Vec<_> = library.instruments.iter().collect();
    instruments.sort_by_key(|instrument| instrument.key);
    for instrument in instruments {
        let label = DrumKey::new(instrument.key).map_or_else(
            || format!("{}?", instrument.abbr),
            |key| format!("{}{}", instrument.abbr, key.label()),
        );
        let style = if cursor_key == Some(instrument.key) {
            Style::default().add_modifier(Modifier::REVERSED)
        } else {
            Style::default()
        };
        spans.push(Span::styled(format!("{label} "), style));
    }
    lines.push(Line::from(spans));
    frame.render_widget(Paragraph::new(lines), area);
    app.mouse.push(
        Rect::new(area.x, area.y, area.width, 1),
        MouseAction::LibraryField(0),
    );

    let playhead = preview::playhead(app, Page::Drums, state.item, state.row);
    for (row, label) in [(1usize, "basic"), (2usize, "final")] {
        let cells: Vec<String> = row_of(&pattern, row)
            .iter()
            .map(|cell| grid::drum_cell(*cell))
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
        let hint = state.error.clone().unwrap_or_else(|| {
            "basic bars 1-3 of 4   final bar 4   1-9/A-F hit  0/Space hold  P preview".to_owned()
        });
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
    if key.code == KeyCode::Enter {
        audition_cell(app, state);
        return true;
    }
    let Some(action) = grid_action(key.code) else {
        return false;
    };
    if key.code == KeyCode::Up || key.code == KeyCode::Down {
        preview::stop(app);
    }
    let Some(reduced) = reduce(app, state, action) else {
        return true;
    };
    apply(app, state, reduced);
    if let DrumsKey::Hex(value) = action
        && !app.is_playing()
        && let Some(instrument) = app.library().instrument_by_key(value).map(|item| item.id)
    {
        edit::audition_instrument(app, instrument);
    }
    true
}

fn grid_action(code: KeyCode) -> Option<DrumsKey> {
    match code {
        KeyCode::Up => Some(DrumsKey::Up),
        KeyCode::Down => Some(DrumsKey::Down),
        KeyCode::Left => Some(DrumsKey::Left),
        KeyCode::Right => Some(DrumsKey::Right),
        KeyCode::Home => Some(DrumsKey::Home),
        KeyCode::End => Some(DrumsKey::End),
        KeyCode::Backspace => Some(DrumsKey::HoldBack),
        KeyCode::Char(' ') => Some(DrumsKey::Hold),
        KeyCode::Char(character) => character.to_digit(16).map(|value| {
            if value == 0 {
                DrumsKey::Hold
            } else {
                DrumsKey::Hex(value as u8)
            }
        }),
        _ => None,
    }
}

/// Reduce one action against the selected pattern's rows and the page cursor.
fn reduce(app: &App, state: &LibraryState, action: DrumsKey) -> Option<Reduced> {
    let pattern = selected(app, state)?;
    drums_grid::reduce(
        &pattern.basic,
        &pattern.final_row,
        (state.row.saturating_sub(1), state.column),
        action,
        &app.library().instruments,
    )
}

/// Write the reduced rows as one undo step and move the page cursor.
fn apply(app: &mut App, state: &mut LibraryState, reduced: Reduced) -> bool {
    let changed = selected(app, state).is_some_and(|pattern| {
        pattern.basic != reduced.basic || pattern.final_row != reduced.final_row
    });
    if changed {
        edit::snapshot(app);
        if let Some(pattern) = selected_mut(app, state) {
            pattern.basic = reduced.basic;
            pattern.final_row = reduced.final_row;
        }
        app.mark_edited();
        state.error = None;
        preview::reload(app, state);
    }
    state.row = reduced.cursor.0 + 1;
    state.column = reduced.cursor.1;
    changed
}

pub(super) fn control_key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    if key.code == KeyCode::Char('c') || key.code == KeyCode::Char('C') {
        // The name row owns its keys; Ctrl+C there must not move the page into the grid.
        if state.row == 0 {
            return false;
        }
        if let Some(reduced) = reduce(app, state, DrumsKey::CopyBasic) {
            apply(app, state, reduced);
        }
        return true;
    }
    false
}

fn audition_cell(app: &mut App, state: &mut LibraryState) {
    let Some(pattern) = selected(app, state) else {
        return;
    };
    let Some(key) = row_of(pattern, state.row)
        .get(state.column)
        .copied()
        .flatten()
    else {
        return;
    };
    let Some(instrument) = app.library().instrument_by_key(key).map(|item| item.id) else {
        return;
    };
    edit::audition_instrument(app, instrument);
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
    edit::snapshot(app);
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
    app.mark_edited();
    state.error = None;
    preview::reload(app, state);
}

pub(super) fn cycle_cell(app: &mut App, state: &mut LibraryState) {
    let (Some(basic), Some(final_row)) = (
        selected(app, state).map(|pattern| pattern.basic),
        selected(app, state).map(|pattern| pattern.final_row),
    ) else {
        return;
    };
    let keys: Vec<u8> = {
        let mut keys: Vec<u8> = app.library().instrument_keys().collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    };
    let Some(reduced) = drums_grid::cycle(
        &basic,
        &final_row,
        state.row.saturating_sub(1),
        state.column,
        &keys,
    ) else {
        return;
    };
    apply(app, state, reduced);
}

pub(super) fn clear_cell(app: &mut App, state: &mut LibraryState) {
    write(app, state, None);
}

pub(super) fn add(app: &mut App, state: &mut LibraryState) {
    let builtin_len = app.builtin.drums.len();
    let (name, id) = {
        let library = app.library();
        (
            edit::unused_number(
                library.drums.iter().map(|pattern| pattern.name.as_str()),
                "Drums ",
            ),
            edit::next_id(library.drums.iter().map(|pattern| pattern.id), builtin_len),
        )
    };
    edit::snapshot(app);
    let Some(library) = edit::library_mut(app) else {
        return;
    };
    library.drums.push(DrumPattern {
        id,
        name: format!("Drums {name}"),
        basic: [None; DRUM_CELLS],
        final_row: [None; DRUM_CELLS],
    });
    let index = library.drums.len() - 1;
    app.mark_edited();
    state.item = index;
    state.row = 1;
    state.column = 0;
    state.snapshot_taken = false;
    edit::leave_name_row(state);
    state.error = None;
}

pub(super) fn copy(app: &mut App, state: &mut LibraryState) {
    let builtin_len = app.builtin.drums.len();
    let Some(source) = app.library().drums.get(state.item).cloned() else {
        return;
    };
    let id = edit::next_id(
        app.library().drums.iter().map(|pattern| pattern.id),
        builtin_len,
    );
    let mut copy = source;
    copy.id = id;
    copy.name = format!("{} copy", copy.name);
    edit::snapshot(app);
    let Some(library) = edit::library_mut(app) else {
        return;
    };
    library.drums.push(copy);
    let index = library.drums.len() - 1;
    app.mark_edited();
    state.item = index;
    state.row = 1;
    state.snapshot_taken = false;
    edit::leave_name_row(state);
    state.error = None;
}
