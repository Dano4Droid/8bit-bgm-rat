//! The Presets sub-page: name plus the preset's generator fields, and Apply.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use super::super::app::App;
use super::super::format::layout_text;
use super::super::generator::{
    GeneratorForm, GeneratorTarget, PresetCarriedFields, Row, default_generator,
};
use super::super::mouse::MouseAction;
use super::super::operations::preset_ops::update_preset_session;
use super::LibraryState;
use super::edit;
use super::rows::Page;
use super::view;
use crate::model::note::bpm;
use crate::model::preset::Preset;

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

/// The preset's carried fields over the open song's generator block, or the
/// built-in default generator when no song is open.
fn form_for(app: &App, preset: &Preset) -> GeneratorForm {
    let mut generator = app.song.as_ref().map_or_else(
        || default_generator(&app.builtin, 0),
        |song| song.generator.clone(),
    );
    PresetCarriedFields::from_preset(preset).apply_to_generator(&mut generator);
    GeneratorForm::from_generator(&generator)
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
    let mut form = form_for(app, &preset);
    form.cycle(row, delta, &library);
    edit::snapshot(app);
    edit::begin_edit(app, state);
    let fields = PresetCarriedFields::from_generator(&form.generator).to_preset_fields();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test_support::RecordingAudio;

    #[test]
    fn form_for_falls_back_to_the_builtin_default_generator_with_no_song() {
        let directory = tempfile::tempdir().expect("temp dir");
        let (audio, _log) = RecordingAudio::new();
        let mut app = App::new(Box::new(audio), directory.path());
        app.song = None;
        let preset = app.builtin.presets[0].clone();
        let form = form_for(&app, &preset);
        assert_eq!(
            PresetCarriedFields::from_generator(&form.generator),
            PresetCarriedFields::from_preset(&preset)
        );
        assert_eq!(form.generator.seed, 0);
        assert_eq!(form.generator.bars, 8);
        assert!(form.generator.share_identical);
        assert_eq!(form.generator.meter, crate::model::step::Meter::COMMON);
        assert_eq!(form.generator.step, 16);
        assert_eq!(form.generator.bass_final_bar, 8);
        assert_eq!(form.generator.drums_final_bar, 4);
        assert_eq!(form.generator.transpose, 0);
    }
}
