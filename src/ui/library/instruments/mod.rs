//! The Instruments sub-page: key, abbr, name, wave, note sweep, envelope and audition.

mod key;

use ratatui::Frame;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::super::app::App;
use super::super::mouse::MouseAction;
use super::LibraryState;
use super::edit;
use crate::model::instrument::{INSTRUMENT_KEY_MAX, INSTRUMENT_KEY_MIN, Instrument};
use crate::model::tone::Wave;

pub(super) use self::key::key;

pub(super) fn selected<'a>(app: &'a App, state: &LibraryState) -> Option<&'a Instrument> {
    app.library().instruments.get(state.item)
}

pub(super) fn selected_mut<'a>(
    app: &'a mut App,
    state: &LibraryState,
) -> Option<&'a mut Instrument> {
    edit::library_mut(app)?.instruments.get_mut(state.item)
}

pub(super) fn draw_editor(app: &mut App, state: &LibraryState, frame: &mut Frame, area: Rect) {
    let Some(instrument) = selected(app, state).cloned() else {
        frame.render_widget(Paragraph::new("no instruments"), area);
        return;
    };
    app.selected_instrument = Some(instrument.id);
    app.selected_tone = None;

    let key = crate::model::note::DrumKey::new(instrument.key)
        .map_or_else(|| "?".to_owned(), |key| key.label().to_string());
    let mut lines = vec![field_line(state, 0, "key", &key)];
    let abbr = if state.row == 1 {
        state
            .name_field
            .as_ref()
            .map_or_else(|| instrument.abbr.clone(), |field| field.value())
    } else {
        instrument.abbr.clone()
    };
    lines.push(field_line(state, 1, "abbr", &abbr));
    let name = if state.row == 2 {
        state
            .name_field
            .as_ref()
            .map_or_else(|| instrument.name.clone(), |field| field.value())
    } else {
        instrument.name.clone()
    };
    lines.push(field_line(state, 2, "name", &name));
    lines.push(field_line(state, 3, "wave", instrument.wave.as_str()));

    let mut sweep = vec![Span::raw(format!("  {:<9} ", "note sweep"))];
    for (index, note) in instrument.notes.iter().enumerate() {
        let focused = state.row == 4 && state.column == index;
        let style = if focused {
            Style::default().add_modifier(Modifier::REVERSED)
        } else {
            Style::default()
        };
        sweep.push(Span::styled(format!("{} ", edit::note_name(*note)), style));
    }
    lines.push(Line::from(sweep));
    lines.push(field_line(state, 5, "decay", &instrument.decay.to_string()));
    lines.push(field_line(
        state,
        6,
        "sustain",
        &instrument.sustain.to_string(),
    ));
    lines.push(field_line(
        state,
        7,
        "velocity",
        &instrument.velocity.to_string(),
    ));
    lines.push(
        Line::from(state.error.clone().unwrap_or_else(|| {
            "Space audition  Ins/Del sweep pitch  digits type  left/right adjust".to_owned()
        }))
        .style(Style::default().add_modifier(Modifier::DIM)),
    );
    frame.render_widget(Paragraph::new(lines), area);

    for row in [0usize, 1, 2, 3, 5, 6, 7] {
        let y = area.y + row as u16;
        if y < area.bottom() {
            app.mouse.push(
                Rect::new(area.x, y, area.width, 1),
                MouseAction::LibraryField(row),
            );
        }
    }
    let sweep_y = area.y + 4;
    if sweep_y < area.bottom() {
        let start = area.x + 13;
        for index in 0..instrument.notes.len() {
            let x = start + index as u16 * 5;
            if x < area.right() {
                app.mouse.push(
                    Rect::new(x, sweep_y, 5.min(area.right() - x), 1),
                    MouseAction::LibraryCell {
                        row: 4,
                        column: index,
                    },
                );
            }
        }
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

pub(super) fn control_key(_app: &mut App, _state: &mut LibraryState, _key: KeyEvent) -> bool {
    false
}

fn smallest_free_key(app: &App) -> Option<u8> {
    (INSTRUMENT_KEY_MIN..=INSTRUMENT_KEY_MAX)
        .find(|key| app.library().instrument_by_key(*key).is_none())
}

pub(super) fn add(app: &mut App, state: &mut LibraryState) {
    let Some(key) = smallest_free_key(app) else {
        state.error = Some("all fifteen drum keys are taken".to_owned());
        return;
    };
    let builtin_len = app.builtin.instruments.len();
    let (number, id) = {
        let library = app.library();
        (
            edit::unused_number(
                library
                    .instruments
                    .iter()
                    .map(|instrument| instrument.name.as_str()),
                "Drum ",
            ),
            edit::next_id(
                library.instruments.iter().map(|instrument| instrument.id),
                builtin_len,
            ),
        )
    };
    let Some(library) = edit::library_mut(app) else {
        return;
    };
    library.instruments.push(Instrument {
        id,
        key,
        abbr: "DR".into(),
        name: format!("Drum {number}"),
        wave: Wave::Noise,
        notes: vec![36],
        decay: 16,
        sustain: 0,
        velocity: 100,
    });
    let index = library.instruments.len() - 1;
    edit::snapshot(app);
    app.mark_edited();
    state.item = index;
    state.row = 0;
    state.column = 0;
    state.snapshot_taken = false;
    edit::leave_name_row(state);
    state.error = None;
}

pub(super) fn copy(app: &mut App, state: &mut LibraryState) {
    let Some(key) = smallest_free_key(app) else {
        state.error = Some("all fifteen drum keys are taken".to_owned());
        return;
    };
    let builtin_len = app.builtin.instruments.len();
    let Some(source) = app.library().instruments.get(state.item).cloned() else {
        return;
    };
    let id = edit::next_id(
        app.library()
            .instruments
            .iter()
            .map(|instrument| instrument.id),
        builtin_len,
    );
    let mut copy = source;
    copy.id = id;
    copy.key = key;
    copy.name = format!("{} copy", copy.name);
    let Some(library) = edit::library_mut(app) else {
        return;
    };
    library.instruments.push(copy);
    let index = library.instruments.len() - 1;
    edit::snapshot(app);
    app.mark_edited();
    state.item = index;
    state.row = 0;
    state.column = 0;
    state.snapshot_taken = false;
    edit::leave_name_row(state);
    state.error = None;
}
