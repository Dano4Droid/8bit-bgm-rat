//! The generator overlay: an enumerated form over the Song page, opened with `g` for the
//! whole song, `Shift+G` for one pattern, or the page's Generate action.
//!
//! `↑`/`↓` move, `←`/`→` cycle enumerated rows and toggle booleans, digits type into
//! `seed`/`bars` and the final-bar rows with the tracker's `numstock` rule,
//! `Backspace` zeroes a typed row and `Enter` toggles a boolean, rerolls the seed or
//! runs an action row (it is a no-op on the final-bar rows). `Ctrl+G` runs the form's
//! primary action row (`Generate song` or `Generate pattern`) from any row.

mod actions;
mod form;
mod preset;
mod render;

pub(crate) use actions::run_generate_song;

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;

use crate::model::library::Library;
use crate::model::note::bpm;

use super::app::App;
use super::format::layout_text;
pub(crate) use form::{
    BASS_QUANTIZE, DENSITIES, GeneratorForm, GeneratorTarget, LOWEST_NOTES, Row, TRANSPOSE_MAX,
    TRANSPOSE_MIN,
};
pub(crate) use preset::{PresetCarriedFields, default_generator};

/// The open overlay's state: the form, the cursor row and the last inline error.
#[derive(Debug, Clone)]
pub(crate) struct GeneratorState {
    pub target: GeneratorTarget,
    pub form: GeneratorForm,
    pub row: usize,
    pub scroll: usize,
    pub error: Option<String>,
}

impl GeneratorState {
    /// Every row the overlay shows for its target, field rows then action rows.
    pub fn rows(&self) -> Vec<Row> {
        self.target.rows()
    }

    /// The row under the cursor.
    pub fn current(&self) -> Row {
        let rows = self.rows();
        rows[self.row.min(rows.len().saturating_sub(1))]
    }

    /// The display text of every visible field value, aligned with the field
    /// rows of `rows()`: rendering indexes this list by a row's position in
    /// the visible list, so it must not be built from the full field list.
    pub fn values(&self, library: &Library) -> Vec<String> {
        self.target
            .fields()
            .iter()
            .map(|row| self.value(*row, library))
            .collect()
    }

    fn value(&self, row: Row, library: &Library) -> String {
        match row {
            Row::Preset => self.form.generator.preset.map_or_else(
                || "(manual)".to_owned(),
                |id| named(id, library.preset(id).map(|preset| preset.name.as_str())),
            ),
            Row::Seed => self.form.generator.seed.to_string(),
            Row::Bars => self.form.generator.bars.to_string(),
            Row::ShareIdentical => yes(self.form.generator.share_identical),
            Row::Transpose => format!("{:+}", self.form.generator.transpose),
            Row::KeepNotes => yes(self.form.keep_notes),
            Row::Chord => named(
                self.form.generator.chord,
                library
                    .chord(self.form.generator.chord)
                    .map(|chord| chord.name.as_str()),
            ),
            Row::PatternChord => named(
                self.form.pattern_chord,
                library
                    .chord(self.form.pattern_chord)
                    .map(|chord| chord.name.as_str()),
            ),
            Row::PatternEntry => (self.form.pattern_entry + 1).to_string(),
            Row::Tempo => format!(
                "{} ({})",
                self.form.generator.speed,
                bpm(self.form.generator.speed)
            ),
            Row::Meter => format!(
                "{}/{}",
                self.form.generator.meter.num, self.form.generator.meter.den
            ),
            Row::StepNote => format!("1/{}", self.form.generator.step),
            Row::Bass => named(
                self.form.generator.bass,
                library
                    .bass(self.form.generator.bass)
                    .map(|bass| bass.name.as_str()),
            ),
            Row::BassQuantize => self.form.generator.bass_quantize.to_string(),
            Row::BassFinalBar => final_bar_text(self.form.generator.bass_final_bar),
            Row::Drums => named(
                self.form.generator.drums,
                library
                    .drums(self.form.generator.drums)
                    .map(|drums| drums.name.as_str()),
            ),
            Row::DrumsFinalBar => final_bar_text(self.form.generator.drums_final_bar),
            Row::MeloTone => named(
                self.form.generator.melo_tone,
                library
                    .tone(self.form.generator.melo_tone)
                    .map(|tone| tone.name.as_str()),
            ),
            Row::SubTone => named(
                self.form.generator.sub_tone,
                library
                    .tone(self.form.generator.sub_tone)
                    .map(|tone| tone.name.as_str()),
            ),
            Row::LowestNote => self.form.generator.melo_lowest_note.to_string(),
            Row::Density => self.form.generator.melo_density.to_string(),
            Row::Use16 => yes(self.form.generator.melo_use16),
            Row::Layout => layout_text(self.form.generator.layout),
            Row::GenerateSong | Row::GeneratePattern | Row::Rebuild => String::new(),
        }
    }
}

/// A library index with its resolved name to the right, `-` when the id has
/// no item in the library.
fn named(id: u32, name: Option<&str>) -> String {
    format!("{id} {}", name.unwrap_or("-"))
}

fn final_bar_text(value: u16) -> String {
    if value == 0 {
        "never".to_owned()
    } else {
        value.to_string()
    }
}

fn yes(value: bool) -> String {
    if value { "on" } else { "off" }.to_owned()
}

/// Open the overlay targeting a Generate song or a Generate pattern.
pub(crate) fn open(app: &mut App, target: GeneratorTarget) {
    let Some(generator) = app.song.as_ref().map(|song| song.generator.clone()) else {
        return;
    };
    app.generator = Some(GeneratorState {
        target,
        form: GeneratorForm::from_generator(&generator),
        row: 0,
        scroll: 0,
        error: None,
    });
}

/// Close the overlay without generating; the form is discarded.
pub(crate) fn close(app: &mut App) {
    app.generator = None;
}

fn set_error(app: &mut App, message: impl Into<String>) {
    if let Some(state) = app.generator.as_mut() {
        state.error = Some(message.into());
    }
}

/// Dispatch one key press while the overlay is open.
pub(crate) fn key(app: &mut App, key: KeyEvent) -> bool {
    if app.generator.is_none() {
        return false;
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return control_key(app, key);
    }
    match key.code {
        KeyCode::Esc => close(app),
        KeyCode::Up => move_row(app, -1),
        KeyCode::Down => move_row(app, 1),
        KeyCode::Left => cycle(app, -1),
        KeyCode::Right => cycle(app, 1),
        KeyCode::Enter => confirm(app),
        KeyCode::Backspace => zero_row(app),
        KeyCode::Char(character) => {
            if let Some(digit) = character.to_digit(10) {
                type_digit(app, digit as u8);
            }
        }
        _ => {}
    }
    true
}

fn control_key(app: &mut App, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Char('g') | KeyCode::Char('G') => {
            match app.generator.as_ref().map(|state| state.target) {
                Some(GeneratorTarget::Song) => actions::request_generate_song(app),
                Some(GeneratorTarget::Pattern) => actions::generate_new_pattern(app),
                None => {}
            }
            true
        }
        KeyCode::Char('r') | KeyCode::Char('R') => {
            actions::regenerate(app, key.modifiers.contains(KeyModifiers::SHIFT));
            true
        }
        KeyCode::Char('b') | KeyCode::Char('B') => {
            actions::rebuild(app);
            true
        }
        KeyCode::Up | KeyCode::Down => true,
        _ => false,
    }
}

fn move_row(app: &mut App, delta: i32) {
    let leaving_transpose = app
        .generator
        .as_ref()
        .is_some_and(|state| state.current() == Row::Transpose);
    let committed = !leaving_transpose || commit_staged_transpose(app);
    let Some(state) = app.generator.as_mut() else {
        return;
    };
    let count = state.rows().len() as i32;
    state.row = (state.row as i32 + delta).rem_euclid(count) as usize;
    if committed {
        state.error = None;
    }
}

fn cycle(app: &mut App, delta: i32) {
    let Some(row) = app.generator.as_ref().map(GeneratorState::current) else {
        return;
    };
    let Some(state) = app.generator.as_mut() else {
        return;
    };
    let library = app
        .song
        .as_ref()
        .map_or(app.builtin.as_ref(), |song| &song.libraries);
    state.form.cycle(row, delta, library);
    state.error = None;
}

/// Confirm a staged transpose against the value the song currently stores.
fn commit_staged_transpose(app: &mut App) -> bool {
    let Some(committed) = app.song.as_ref().map(|song| song.generator.transpose) else {
        return true;
    };
    actions::commit_transpose(app, committed)
}

fn confirm(app: &mut App) {
    let Some(row) = app.generator.as_ref().map(GeneratorState::current) else {
        return;
    };
    match row {
        Row::ShareIdentical | Row::KeepNotes | Row::Use16 => cycle(app, 1),
        Row::Seed => {
            if let Some(state) = app.generator.as_mut() {
                state.form.generator.seed = rand::random::<u64>();
                state.form.generator.preset = None;
                state.error = None;
            }
        }
        Row::Bars => {
            if let Some(state) = app.generator.as_mut() {
                state.error = None;
            }
        }
        Row::Transpose => {
            commit_staged_transpose(app);
        }
        Row::GenerateSong => actions::request_generate_song(app),
        Row::GeneratePattern => actions::generate_new_pattern(app),
        Row::Rebuild => actions::rebuild(app),
        _ => {}
    }
}

fn zero_row(app: &mut App) {
    let Some(row) = app.generator.as_ref().map(GeneratorState::current) else {
        return;
    };
    if let Some(state) = app.generator.as_mut() {
        state.form.zero(row);
        state.error = None;
    }
}

fn type_digit(app: &mut App, digit: u8) {
    let Some(row) = app.generator.as_ref().map(GeneratorState::current) else {
        return;
    };
    if let Some(state) = app.generator.as_mut() {
        state.form.type_digit(row, digit);
        state.error = None;
    }
}

/// Draw the overlay form into the content area.
pub(crate) fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    render::draw(app, frame, area);
}
