//! The Tones sub-page: name, wave, ADSR, vibrato, a read-only graph and audition.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::super::app::App;
use super::super::mouse::MouseAction;
use super::super::operations::ToneFields;
use super::super::operations::library_edit_ops::update_tone_session;
use super::LibraryState;
use super::edit;
use super::view;
use crate::model::tone::{TONE_SUSTAIN_MAX, TONE_TIME_MAX, Tone, Wave};

fn selected<'a>(app: &'a App, state: &LibraryState) -> Option<&'a Tone> {
    app.library().tones.get(state.item)
}

pub(super) fn draw_editor(app: &mut App, state: &LibraryState, frame: &mut Frame, area: Rect) {
    let Some(tone) = selected(app, state).cloned() else {
        frame.render_widget(Paragraph::new("no tones"), area);
        return;
    };
    app.selected_tone = Some(tone.id);
    app.selected_instrument = None;

    let name = state
        .name_field
        .as_ref()
        .map_or_else(|| tone.name.clone(), |field| field.value());
    let mut lines = vec![view::field_line(state, 0, "name", &name)];
    lines.push(view::field_line(state, 1, "wave", tone.wave.as_str()));
    for (row, label, value) in [
        (2usize, "attack", tone.attack),
        (3, "decay", tone.decay),
        (4, "sustain", tone.sustain),
        (5, "release", tone.release),
        (6, "vibrato", tone.vibrato),
    ] {
        lines.push(view::field_line(state, row, label, &value.to_string()));
    }
    lines.push(Line::from(format!(
        "  graph  A {}  D {}  S {}  R {}",
        bar(tone.attack, TONE_TIME_MAX),
        bar(tone.decay, TONE_TIME_MAX),
        bar(tone.sustain, TONE_SUSTAIN_MAX),
        bar(tone.release, TONE_TIME_MAX)
    )));
    let hint = state.error.clone().unwrap_or_else(|| {
        "Space audition  left/right adjust  digits type  Backspace zero".to_owned()
    });
    lines.push(Line::from(hint).style(Style::default().add_modifier(Modifier::DIM)));
    frame.render_widget(Paragraph::new(lines), area);

    for row in 0..7 {
        let y = area.y + row as u16;
        if y < area.bottom() {
            app.mouse.push(
                Rect::new(area.x, y, area.width, 1),
                MouseAction::LibraryField(row),
            );
        }
    }
}

fn bar(value: u8, max: u8) -> String {
    let width = 10usize;
    let filled = usize::from(value) * width / usize::from(max.max(1));
    format!("{}{}", "▇".repeat(filled), "·".repeat(width - filled))
}

pub(super) fn key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    if state.row == 0 {
        return match key.code {
            KeyCode::Down => {
                state.row = 1;
                true
            }
            KeyCode::Up => {
                state.row = 6;
                true
            }
            _ => false,
        };
    }
    match key.code {
        KeyCode::Up => {
            state.row = (state.row + 6) % 7;
            state.numstock = 0;
            true
        }
        KeyCode::Down => {
            state.row = (state.row + 1) % 7;
            state.numstock = 0;
            true
        }
        KeyCode::Left => {
            adjust(app, state, -1);
            true
        }
        KeyCode::Right => {
            adjust(app, state, 1);
            true
        }
        KeyCode::Char(' ') => {
            audition(app, state);
            true
        }
        KeyCode::Backspace => {
            erase(app, state);
            true
        }
        KeyCode::Char(character) => {
            let Some(digit) = character.to_digit(10) else {
                return false;
            };
            accumulate(app, state, digit as u8);
            true
        }
        _ => false,
    }
}

pub(super) fn control_key(_app: &mut App, _state: &mut LibraryState, _key: KeyEvent) -> bool {
    false
}

fn adjust(app: &mut App, state: &mut LibraryState, delta: i32) {
    if state.row == 1 {
        let Some(tone) = selected(app, state) else {
            return;
        };
        let wave = edit::cycle_wave(tone.wave, delta);
        write(
            app,
            state,
            ToneFields {
                wave: Some(wave),
                ..ToneFields::default()
            },
        );
        audition(app, state);
        return;
    }
    let Some(tone) = selected(app, state) else {
        return;
    };
    let value = field_value(tone, state.row);
    let max = if state.row == 4 {
        TONE_SUSTAIN_MAX
    } else {
        TONE_TIME_MAX
    };
    let next = (i32::from(value) + delta).clamp(0, i32::from(max)) as u8;
    set_value(app, state, next);
    audition(app, state);
}

fn erase(app: &mut App, state: &mut LibraryState) {
    if state.row == 1 {
        write(
            app,
            state,
            ToneFields {
                wave: Some(Wave::Pulse),
                ..ToneFields::default()
            },
        );
        audition(app, state);
        return;
    }
    set_value(app, state, 0);
    audition(app, state);
}

fn accumulate(app: &mut App, state: &mut LibraryState, digit: u8) {
    let max = if state.row == 4 {
        u32::from(TONE_SUSTAIN_MAX)
    } else {
        u32::from(TONE_TIME_MAX)
    };
    let value = edit::accumulate(state.numstock, digit, max);
    state.numstock = value;
    set_value(app, state, value as u8);
    audition(app, state);
}

fn field_value(tone: &Tone, row: usize) -> u8 {
    match row {
        2 => tone.attack,
        3 => tone.decay,
        4 => tone.sustain,
        5 => tone.release,
        _ => tone.vibrato,
    }
}

fn set_value(app: &mut App, state: &mut LibraryState, value: u8) {
    let row = state.row;
    let fields = match row {
        2 => ToneFields {
            attack: Some(value),
            ..ToneFields::default()
        },
        3 => ToneFields {
            decay: Some(value),
            ..ToneFields::default()
        },
        4 => ToneFields {
            sustain: Some(value),
            ..ToneFields::default()
        },
        5 => ToneFields {
            release: Some(value),
            ..ToneFields::default()
        },
        _ => ToneFields {
            vibrato: Some(value),
            ..ToneFields::default()
        },
    };
    write(app, state, fields);
}

fn write(app: &mut App, state: &mut LibraryState, fields: ToneFields) {
    let Some(tone) = selected(app, state) else {
        return;
    };
    let id = tone.id;
    edit::begin_edit(app, state);
    let _ = update_tone_session(app, id, fields);
    edit::touched(app, state);
}

fn audition(app: &mut App, state: &mut LibraryState) {
    let Some(tone) = selected(app, state) else {
        return;
    };
    let id = tone.id;
    app.selected_tone = Some(id);
    edit::audition_tone(app, id);
}
