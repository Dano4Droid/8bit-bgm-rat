//! The Presets sub-page: name plus the preset's generator fields, and Apply.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::super::app::App;
use super::super::format::layout_text;
use super::super::generator::{GeneratorForm, GeneratorTarget, Row};
use super::super::mouse::MouseAction;
use super::LibraryState;
use super::edit;
use super::rows::Page;
use crate::model::ids::PresetId;
use crate::model::preset::Preset;
use crate::model::song::SongGenerator;
use crate::model::step::Meter;

const FIELD_ROWS: [Row; 11] = [
    Row::Tempo,
    Row::Chord,
    Row::Bass,
    Row::BassQuantize,
    Row::Drums,
    Row::MeloTone,
    Row::SubTone,
    Row::LowestNote,
    Row::Density,
    Row::Use16,
    Row::Layout,
];

fn selected<'a>(app: &'a App, state: &LibraryState) -> Option<&'a Preset> {
    app.library().presets.get(state.item)
}

fn form_for(preset: &Preset) -> GeneratorForm {
    GeneratorForm::from_generator(&SongGenerator {
        preset: Some(preset.id),
        seed: 0,
        bars: 8,
        share_identical: true,
        speed: preset.speed,
        meter: Meter::COMMON,
        step: 16,
        chord: preset.chord,
        bass: preset.bass,
        bass_quantize: preset.bass_quantize,
        drums: preset.drums,
        melo_tone: preset.melo_tone,
        sub_tone: preset.sub_tone,
        melo_lowest_note: preset.melo_lowest_note,
        melo_density: preset.melo_density,
        melo_use16: preset.melo_use16,
        transpose: 0,
        layout: preset.layout,
    })
}

fn write_preset(preset: &mut Preset, form: &GeneratorForm) {
    preset.speed = form.speed;
    preset.chord = form.chord;
    preset.bass = form.bass;
    preset.bass_quantize = form.bass_quantize;
    preset.drums = form.drums;
    preset.melo_tone = form.melo_tone;
    preset.sub_tone = form.sub_tone;
    preset.melo_lowest_note = form.melo_lowest_note;
    preset.melo_density = form.melo_density;
    preset.melo_use16 = form.melo_use16;
    preset.layout = form.layout;
}

fn preset_from_form(id: PresetId, name: String, form: &GeneratorForm) -> Preset {
    Preset {
        id,
        name,
        speed: form.speed,
        chord: form.chord,
        bass: form.bass,
        bass_quantize: form.bass_quantize,
        drums: form.drums,
        melo_tone: form.melo_tone,
        sub_tone: form.sub_tone,
        melo_lowest_note: form.melo_lowest_note,
        melo_density: form.melo_density,
        melo_use16: form.melo_use16,
        layout: form.layout,
    }
}

/// The value column for every field row.
fn values(app: &App, preset: &Preset) -> Vec<String> {
    let _ = app;
    vec![
        format!("{} ({} BPM)", preset.speed, 28800 / preset.speed.max(1)),
        preset.chord.to_string(),
        preset.bass.to_string(),
        preset.bass_quantize.to_string(),
        preset.drums.to_string(),
        preset.melo_tone.to_string(),
        preset.sub_tone.to_string(),
        preset.melo_lowest_note.to_string(),
        preset.melo_density.to_string(),
        if preset.melo_use16 { "on" } else { "off" }.to_owned(),
        layout_text(preset.layout),
    ]
}

pub(super) fn draw_editor(app: &mut App, state: &LibraryState, frame: &mut Frame, area: Rect) {
    let Some(preset) = selected(app, state).cloned() else {
        frame.render_widget(Paragraph::new("no presets"), area);
        return;
    };
    let mut lines = Vec::new();
    for (index, label) in Page::Presets.rows().iter().enumerate() {
        let value = if index == 0 {
            state
                .name_field
                .as_ref()
                .map_or_else(|| preset.name.clone(), |field| field.value())
        } else {
            values(app, &preset)
                .get(index - 1)
                .cloned()
                .unwrap_or_default()
        };
        let focused = state.row == index;
        let marker = if focused { ">" } else { " " };
        lines.push(field_line(marker, label, &value, focused));
    }
    lines.push(Line::from(error_text(state)));
    frame.render_widget(Paragraph::new(lines), area);

    for index in 0..Page::Presets.rows().len() {
        let y = area.y + index as u16;
        if y < area.bottom() {
            app.mouse.push(
                Rect::new(area.x, y, area.width, 1),
                MouseAction::LibraryField(index),
            );
        }
    }
}

fn field_line(marker: &str, label: &str, value: &str, focused: bool) -> Line<'static> {
    let line = Line::from(format!("{marker} {label:<14} {value}"));
    if focused {
        line.style(Style::default().add_modifier(Modifier::REVERSED))
    } else {
        line
    }
}

fn error_text(state: &LibraryState) -> String {
    state
        .error
        .clone()
        .unwrap_or_else(|| "left/right cycle  Tab next surface  P preview on grids".to_owned())
}

pub(super) fn key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Up => move_row(state, -1),
        KeyCode::Down => move_row(state, 1),
        KeyCode::Left => adjust(app, state, -1),
        KeyCode::Right => adjust(app, state, 1),
        KeyCode::Enter => {
            if state.row == 10 {
                adjust(app, state, 1);
            }
        }
        _ => return false,
    }
    true
}

pub(super) fn control_key(_app: &mut App, _state: &mut LibraryState, _key: KeyEvent) -> bool {
    false
}

fn move_row(state: &mut LibraryState, delta: i32) {
    let count = Page::Presets.rows().len() as i32;
    if state.row == 0 {
        edit::leave_name_row(state);
    }
    state.row = (state.row as i32 + delta).rem_euclid(count) as usize;
    state.numstock = 0;
}

fn adjust(app: &mut App, state: &mut LibraryState, delta: i32) {
    if state.row == 0 {
        return;
    }
    let Some(preset) = selected(app, state).cloned() else {
        return;
    };
    let row = FIELD_ROWS[state.row - 1];
    let library = app.library().clone();
    let mut form = form_for(&preset);
    form.cycle(row, delta, &library);
    let Some(library) = edit::library_mut(app) else {
        return;
    };
    if let Some(target) = library.presets.get_mut(state.item) {
        write_preset(target, &form);
    }
    edit::begin_edit(app, state);
    edit::touched(app, state);
}

pub(super) fn add(app: &mut App, state: &mut LibraryState) {
    let builtin_len = app.builtin.presets.len();
    let (name, id) = {
        let library = app.library();
        (
            edit::unused_number(
                library.presets.iter().map(|preset| preset.name.as_str()),
                "Preset ",
            ),
            edit::next_id(library.presets.iter().map(|preset| preset.id), builtin_len),
        )
    };
    let form = app
        .generator
        .as_ref()
        .map(|open| open.form.clone())
        .or_else(|| {
            app.song
                .as_ref()
                .map(|song| GeneratorForm::from_generator(&song.generator))
        })
        .unwrap_or_else(|| {
            form_for(&Preset {
                id,
                name: String::new(),
                speed: 216,
                chord: 0,
                bass: 0,
                bass_quantize: 14,
                drums: 0,
                melo_tone: 0,
                sub_tone: 0,
                melo_lowest_note: 28,
                melo_density: 2,
                melo_use16: true,
                layout: crate::model::layout::Layout::SUB_DRUMS,
            })
        });
    let preset = preset_from_form(id, format!("Preset {name}"), &form);
    let Some(library) = edit::library_mut(app) else {
        return;
    };
    library.presets.push(preset);
    let index = library.presets.len() - 1;
    edit::snapshot(app);
    app.mark_edited();
    state.item = index;
    state.snapshot_taken = false;
    state.row = 0;
    edit::leave_name_row(state);
    state.error = None;
}

pub(super) fn copy(app: &mut App, state: &mut LibraryState) {
    let builtin_len = app.builtin.presets.len();
    let Some(source) = app.library().presets.get(state.item).cloned() else {
        return;
    };
    let id = edit::next_id(
        app.library().presets.iter().map(|preset| preset.id),
        builtin_len,
    );
    let mut copy = source;
    copy.id = id;
    copy.name = format!("{} copy", copy.name);
    let Some(library) = edit::library_mut(app) else {
        return;
    };
    library.presets.push(copy);
    let index = library.presets.len() - 1;
    edit::snapshot(app);
    app.mark_edited();
    state.item = index;
    state.snapshot_taken = false;
    state.row = 0;
    edit::leave_name_row(state);
    state.error = None;
}

pub(super) fn apply(app: &mut App, state: &mut LibraryState) {
    let Some(preset) = selected(app, state).cloned() else {
        return;
    };
    if app.generator.is_none() {
        super::super::generator::open(app, GeneratorTarget::Song);
    }
    let Some(open) = app.generator.as_mut() else {
        return;
    };
    open.form.apply_preset(&preset);
    open.error = None;
    state.error = None;
    app.set_status(format!("Applied {}", preset.name));
}
