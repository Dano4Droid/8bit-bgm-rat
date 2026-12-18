//! The Presets sub-page: name plus the preset's generator fields, and Apply.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::super::app::App;
use super::super::format::layout_text;
use super::super::generator::{GeneratorForm, GeneratorTarget, Row};
use super::super::mouse::MouseAction;
use super::super::operations::PresetFields;
use super::super::operations::library_edit_ops::update_preset_session;
use super::LibraryState;
use super::edit;
use super::rows::Page;
use super::view;
use crate::model::note::bpm;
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
        bass_final_bar: 8,
        drums: preset.drums,
        drums_final_bar: 4,
        melo_tone: preset.melo_tone,
        sub_tone: preset.sub_tone,
        melo_lowest_note: preset.melo_lowest_note,
        melo_density: preset.melo_density,
        melo_use16: preset.melo_use16,
        transpose: 0,
        layout: preset.layout,
    })
}

/// The value column for every field row.
fn values(preset: &Preset) -> Vec<String> {
    vec![
        format!("{} ({} BPM)", preset.speed, bpm(preset.speed)),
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
            values(&preset).get(index - 1).cloned().unwrap_or_default()
        };
        lines.push(view::field_line(state, index, label, &value));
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
    edit::snapshot(app);
    edit::begin_edit(app, state);
    let fields = PresetFields {
        speed: Some(form.speed),
        chord: Some(form.chord),
        bass: Some(form.bass),
        bass_quantize: Some(form.bass_quantize),
        drums: Some(form.drums),
        melo_tone: Some(form.melo_tone),
        sub_tone: Some(form.sub_tone),
        melo_lowest_note: Some(form.melo_lowest_note),
        melo_density: Some(form.melo_density),
        melo_use16: Some(form.melo_use16),
        layout: Some(form.layout),
    };
    let _ = update_preset_session(app, preset.id, fields);
    edit::touched(app, state);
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
