//! The tracker's tone editor: seven rows over the cursor lane's effective tone.
//!
//! The editor writes the song's tone live. One undo snapshot is taken per editing
//! session, on the first mutation, so typing a name does not fill the stack. Wave and
//! ADSR changes re-audition the tone; the name does not.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};

use crate::model::ids::ToneId;
use crate::model::tone::{TONE_SUSTAIN_MAX, TONE_TIME_MAX, Wave};

use super::super::app::App;
use super::super::operations::ToneFields;
use super::super::operations::library_edit_ops::update_tone_session;
use super::resolve::{self};
use super::{dim, popup_area};

/// Rows of the tone editor.
const PARAMETERS: [&str; 7] = [
    "name", "wave", "attack", "decay", "sustain", "release", "vibrato",
];
const WAVES: [Wave; 4] = [Wave::Pulse, Wave::Square, Wave::Triangle, Wave::Noise];

/// Open tone-editor state.
#[derive(Debug, Clone, Default)]
pub struct ToneEditor {
    pub editing: bool,
    pub tone_id: ToneId,
    pub row: usize,
    /// Digits accumulated for the focused numeric row.
    pub numstock: u32,
    /// Whether the session already pushed its one undo snapshot.
    pub pushed: bool,
}

/// Open the tone editor on the cursor lane's effective tone.
pub(crate) fn open(app: &mut App) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    let tone = cursor_tone(app, tracker);
    let Some(tracker) = app.tracker.as_mut() else {
        return;
    };
    tracker.tone.editing = true;
    tracker.tone.row = 0;
    tracker.tone.numstock = 0;
    tracker.tone.pushed = false;
    if let Some(tone) = tone {
        tracker.tone.tone_id = tone;
    }
}

/// The effective tone of the cursor lane at the cursor step.
pub(crate) fn cursor_tone(app: &App, tracker: &super::TrackerState) -> Option<ToneId> {
    let song = app.song.as_ref()?;
    let pattern = song.pattern(tracker.pattern_id)?;
    let lane = tracker.cursor_lane()?;
    let resolved = resolve::resolve(song, pattern, tracker.anchor, tracker.cursor_step);
    resolved
        .lanes
        .into_iter()
        .find(|(candidate, _)| *candidate == lane)
        .map(|(_, state)| state.tone)
}

pub(crate) fn key(app: &mut App, key: KeyEvent) -> bool {
    let Some(tone_id) = app.tracker.as_ref().map(|tracker| tracker.tone.tone_id) else {
        return false;
    };
    match key.code {
        KeyCode::Tab | KeyCode::Esc => {
            if let Some(tracker) = app.tracker.as_mut() {
                tracker.tone.editing = false;
            }
            true
        }
        KeyCode::Up | KeyCode::Down => {
            let delta = if key.code == KeyCode::Up { -1 } else { 1 };
            if let Some(tracker) = app.tracker.as_mut() {
                tracker.tone.row =
                    (tracker.tone.row as i32 + delta).rem_euclid(PARAMETERS.len() as i32) as usize;
                tracker.tone.numstock = 0;
            }
            true
        }
        KeyCode::Left | KeyCode::Right => {
            let delta = if key.code == KeyCode::Left { -1 } else { 1 };
            adjust(app, tone_id, delta);
            true
        }
        KeyCode::Backspace if key.modifiers.is_empty() => {
            erase(app, tone_id);
            true
        }
        KeyCode::Char(character) => {
            let row = app.tracker.as_ref().map_or(0, |tracker| tracker.tone.row);
            if row == 0 {
                if character.is_ascii_alphanumeric() || matches!(character, ' ' | '-' | '_') {
                    edit_name(app, tone_id, character);
                }
                true
            } else if let Some(digit) = character.to_digit(10) {
                accumulate(app, tone_id, digit);
                true
            } else {
                false
            }
        }
        _ => false,
    }
}

fn adjust(app: &mut App, tone_id: ToneId, delta: i32) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    let row = tracker.tone.row;
    match row {
        0 => cycle_tone(app, delta),
        1 => cycle_wave(app, tone_id, delta),
        _ => {
            let value = tone_field(app, tone_id, row).map(i32::from).unwrap_or(0);
            set_field(app, tone_id, row, value + delta);
            reaudition(app);
        }
    }
}

fn cycle_tone(app: &mut App, delta: i32) {
    let Some(song) = app.song.as_ref() else {
        return;
    };
    if song.libraries.tones.is_empty() {
        return;
    }
    let current = app
        .tracker
        .as_ref()
        .map_or(0, |tracker| tracker.tone.tone_id);
    let index = song
        .libraries
        .tones
        .iter()
        .position(|tone| tone.id == current)
        .unwrap_or(0);
    let len = song.libraries.tones.len() as i32;
    let next = (index as i32 + delta).rem_euclid(len) as usize;
    let id = song.libraries.tones[next].id;
    let name = song.libraries.tones[next].name.clone();
    if let Some(tracker) = app.tracker.as_mut() {
        tracker.tone.tone_id = id;
    }
    app.tracker_lane_tone = Some(id);
    app.set_status(name);
    reaudition(app);
}

fn cycle_wave(app: &mut App, tone_id: ToneId, delta: i32) {
    let Some(wave) = tone_field_wave(app, tone_id) else {
        return;
    };
    let index = WAVES
        .iter()
        .position(|candidate| *candidate == wave)
        .unwrap_or(0);
    let next = (index as i32 + delta).rem_euclid(WAVES.len() as i32) as usize;
    mutate(
        app,
        tone_id,
        ToneFields {
            wave: Some(WAVES[next]),
            ..ToneFields::default()
        },
    );
    reaudition(app);
}

fn edit_name(app: &mut App, tone_id: ToneId, character: char) {
    let too_long = app
        .song
        .as_ref()
        .and_then(|song| song.libraries.tone(tone_id))
        .is_some_and(|tone| tone.name.chars().count() >= crate::ui::widgets::NAME_MAX_CHARS);
    if too_long {
        return;
    }
    let mut name = app
        .song
        .as_ref()
        .and_then(|song| song.libraries.tone(tone_id))
        .map_or_else(String::new, |tone| tone.name.clone());
    name.push(character);
    mutate(
        app,
        tone_id,
        ToneFields {
            name: Some(name),
            ..ToneFields::default()
        },
    );
}

fn erase(app: &mut App, tone_id: ToneId) {
    let Some(row) = app.tracker.as_ref().map(|tracker| tracker.tone.row) else {
        return;
    };
    match row {
        0 => {
            let name = app
                .song
                .as_ref()
                .and_then(|song| song.libraries.tone(tone_id))
                .map(|tone| tone.name.clone())
                .unwrap_or_default();
            if name.is_empty() {
                return;
            }
            let mut chars: Vec<char> = name.chars().collect();
            chars.pop();
            let name: String = chars.into_iter().collect();
            mutate(
                app,
                tone_id,
                ToneFields {
                    name: Some(name),
                    ..ToneFields::default()
                },
            );
        }
        1 => {
            mutate(
                app,
                tone_id,
                ToneFields {
                    wave: Some(Wave::Pulse),
                    ..ToneFields::default()
                },
            );
            reaudition(app);
        }
        _ => {
            set_field(app, tone_id, row, 0);
            reaudition(app);
        }
    }
}

fn accumulate(app: &mut App, tone_id: ToneId, digit: u32) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    let row = tracker.tone.row;
    let stock = tracker
        .tone
        .numstock
        .saturating_mul(10)
        .saturating_add(digit);
    let (max, value) = if row == 4 {
        (
            u32::from(TONE_SUSTAIN_MAX),
            stock.min(u32::from(TONE_SUSTAIN_MAX)),
        )
    } else {
        (
            u32::from(TONE_TIME_MAX),
            stock.min(u32::from(TONE_TIME_MAX)),
        )
    };
    if let Some(tracker) = app.tracker.as_mut() {
        tracker.tone.numstock = stock.min(max);
    }
    set_field(app, tone_id, row, value as i32);
    reaudition(app);
}

fn tone_field(app: &App, tone_id: ToneId, row: usize) -> Option<u8> {
    let tone = app.song.as_ref()?.libraries.tone(tone_id)?;
    match row {
        2 => Some(tone.attack),
        3 => Some(tone.decay),
        4 => Some(tone.sustain),
        5 => Some(tone.release),
        6 => Some(tone.vibrato),
        _ => None,
    }
}

fn tone_field_wave(app: &App, tone_id: ToneId) -> Option<Wave> {
    app.song
        .as_ref()?
        .libraries
        .tone(tone_id)
        .map(|tone| tone.wave)
}

fn set_field(app: &mut App, tone_id: ToneId, row: usize, value: i32) {
    let clamped = value.clamp(0, 240) as u8;
    let clamped = if row == 4 {
        value.clamp(0, 100) as u8
    } else {
        clamped
    };
    let fields = match row {
        2 => ToneFields {
            attack: Some(clamped),
            ..ToneFields::default()
        },
        3 => ToneFields {
            decay: Some(clamped),
            ..ToneFields::default()
        },
        4 => ToneFields {
            sustain: Some(clamped),
            ..ToneFields::default()
        },
        5 => ToneFields {
            release: Some(clamped),
            ..ToneFields::default()
        },
        6 => ToneFields {
            vibrato: Some(clamped),
            ..ToneFields::default()
        },
        _ => ToneFields::default(),
    };
    mutate(app, tone_id, fields);
}

fn mutate(app: &mut App, tone_id: ToneId, fields: ToneFields) {
    if app
        .tracker
        .as_ref()
        .is_none_or(|tracker| !tracker.tone.pushed)
    {
        app.push_undo();
        if let Some(tracker) = app.tracker.as_mut() {
            tracker.tone.pushed = true;
        }
    }
    let _ = update_tone_session(app, tone_id, fields);
    app.mark_edited();
    app.tracker_lane_tone = Some(tone_id);
}

fn reaudition(app: &mut App) {
    let note = app.last_strip_note.unwrap_or_else(|| {
        app.song
            .as_ref()
            .map_or(28, |song| song.generator.melo_lowest_note)
    });
    app.audition(note);
}

pub(crate) fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    let panel = popup_area(area, 46, 10);
    super::clear(frame, panel);
    let Some(song) = app.song.as_ref() else {
        return;
    };
    let Some(tone) = song.libraries.tone(tracker.tone.tone_id) else {
        frame.render_widget(Paragraph::new("no tone"), panel);
        return;
    };
    let mut lines = Vec::new();
    for (row, parameter) in PARAMETERS.iter().enumerate() {
        let value = match row {
            0 => tone.name.clone(),
            1 => tone.wave.as_str().to_owned(),
            2 => tone.attack.to_string(),
            3 => tone.decay.to_string(),
            4 => tone.sustain.to_string(),
            5 => tone.release.to_string(),
            _ => tone.vibrato.to_string(),
        };
        let prefix = if row == tracker.tone.row { ">" } else { " " };
        let mut line = Line::from(format!("{prefix} {parameter:<8} {value}"));
        if row == tracker.tone.row {
            line = line.style(Style::default().add_modifier(Modifier::REVERSED));
        }
        lines.push(line);
    }
    lines.push(Line::from(dim("up/down row  left/right adjust  Esc close")));
    frame.render_widget(
        Paragraph::new(lines)
            .block(Block::bordered().title(format!("Tone {}:{}", tracker.tone.tone_id, tone.name))),
        panel,
    );
}
