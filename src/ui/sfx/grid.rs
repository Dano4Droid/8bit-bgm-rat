//! SFX tracker grid input, cursor movement and grid actions.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::super::app::App;
use crate::sfx::GridCell;

use super::key::select_voice;

const NOTE_KEYS: [(char, u8); 12] = [
    ('c', 0),
    ('f', 1),
    ('v', 2),
    ('g', 3),
    ('b', 4),
    ('n', 5),
    ('j', 6),
    ('m', 7),
    ('k', 8),
    (',', 9),
    ('l', 10),
    ('.', 11),
];

const STALE_MESSAGE: &str = "Convert to grid first (Ctrl+G)";
const COMMAND_HINT: &str = "Press Enter to edit command";

fn note_semitone(code: KeyCode) -> Option<u8> {
    let KeyCode::Char(character) = code else {
        return None;
    };
    let lower = character.to_ascii_lowercase();
    NOTE_KEYS
        .iter()
        .find(|(key, _)| *key == lower)
        .map(|(_, semitone)| *semitone)
}

impl App {
    /// Convert the authoritative texts to the grid, leaving it stale on any
    /// refusal with per-voice Pyxel/conversion reasons in the status line.
    pub(crate) fn convert_sfx_to_grid(&mut self) {
        self.stop_sfx_playback_for_edit();
        self.close_sfx_typing_group();
        let result = match self.sfx.as_mut() {
            Some(sfx) => sfx.convert_to_grid(),
            None => return,
        };
        match result {
            Ok(()) => {
                self.clamp_sfx_grid_view();
                self.set_status("Converted to grid");
            }
            Err(error) => {
                self.clamp_sfx_grid_view();
                self.set_status(error.message());
            }
        }
    }

    /// Trim the selected voice's end to the grid cursor row plus one.
    pub(crate) fn trim_sfx_selected_to_cursor(&mut self) {
        let selected = super::editor::selected_voice(self);
        let row = self.sfx_ui.grid_row;
        self.close_sfx_typing_group();
        let result = match self.sfx.as_mut() {
            Some(sfx) => sfx.trim_grid_voice(selected, row),
            None => return,
        };
        match result {
            Ok(true) => {
                self.stop_sfx_playback_for_edit();
                self.sync_text_cursor();
                self.clamp_sfx_grid_view();
                self.set_status("Trimmed");
            }
            Ok(false) => self.set_status("Nothing to trim"),
            Err(error) => self.set_status(error.message()),
        }
    }
}

/// Handle one grid-focus key.
pub(crate) fn grid_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('?') => {
            app.open_help_overlay();
            return;
        }
        KeyCode::Char('[') if !key.modifiers.contains(KeyModifiers::SHIFT) => {
            app.cycle_tab(false);
            return;
        }
        KeyCode::Char(']') if !key.modifiers.contains(KeyModifiers::SHIFT) => {
            app.cycle_tab(true);
            return;
        }
        KeyCode::Up => {
            move_vertical(app, -1);
            return;
        }
        KeyCode::Down => {
            move_vertical(app, 1);
            return;
        }
        KeyCode::PageUp => {
            move_vertical(app, -10);
            return;
        }
        KeyCode::PageDown => {
            move_vertical(app, 10);
            return;
        }
        KeyCode::Home => {
            app.sfx_ui.grid_row = 0;
            app.status.clear();
            return;
        }
        KeyCode::End => {
            app.sfx_ui.grid_row = grid_max_row(app);
            app.status.clear();
            return;
        }
        KeyCode::Left => {
            move_horizontal(app, -1);
            return;
        }
        KeyCode::Right => {
            move_horizontal(app, 1);
            return;
        }
        KeyCode::Enter => {
            enter_cell(app);
            return;
        }
        _ => {}
    }

    let Some(sfx) = app.sfx.as_ref() else {
        return;
    };
    let voice = app.sfx_ui.grid_column / 2;
    let on_command = app.sfx_ui.grid_column % 2 == 1;
    let is_edit_key = matches!(
        key.code,
        KeyCode::Char(' ')
            | KeyCode::Backspace
            | KeyCode::Char('r')
            | KeyCode::Char('R')
            | KeyCode::Char('-')
            | KeyCode::Char(_)
    );
    if !is_edit_key {
        app.set_status("Close SFX to return to music");
        return;
    }
    if on_command {
        if sfx.grid_synced() {
            app.set_status(COMMAND_HINT);
        } else {
            app.set_status(STALE_MESSAGE);
        }
        return;
    }
    if !sfx.grid_synced() {
        app.set_status(STALE_MESSAGE);
        return;
    }

    let cell = match key.code {
        KeyCode::Char(' ') => Some(GridCell::Hold),
        KeyCode::Backspace => Some(GridCell::Hold),
        KeyCode::Char('r') | KeyCode::Char('R') | KeyCode::Char('-') => Some(GridCell::Rest),
        KeyCode::Char(_) => note_semitone(key.code).map(|semitone| {
            let octave = i16::from(app.sfx_ui.entry_octave);
            let pitch = (octave + 1) * 12 + i16::from(semitone);
            GridCell::Note(pitch as u8)
        }),
        _ => None,
    };
    let Some(cell) = cell else {
        app.set_status("Close SFX to return to music");
        return;
    };
    let row = app.sfx_ui.grid_row;
    let result = app
        .sfx
        .as_mut()
        .map(|sfx| sfx.set_grid_cell(voice, row, cell));
    match result {
        Some(Ok(changed)) => {
            if changed {
                app.stop_sfx_playback_for_edit();
            }
            if let GridCell::Note(pitch) = cell {
                app.sfx_audition_note(pitch);
            }
            app.sync_text_cursor();
            app.status.clear();
        }
        Some(Err(error)) => app.set_status(error.message()),
        None => {}
    }
}

fn enter_cell(app: &mut App) {
    let on_command = app.sfx_ui.grid_column % 2 == 1;
    if !on_command {
        app.toggle_sfx_playback();
        return;
    }
    let synced = app.sfx.as_ref().is_some_and(|sfx| sfx.grid_synced());
    if !synced {
        app.set_status(STALE_MESSAGE);
        return;
    }
    super::command::open(app);
}

fn grid_max_row(app: &App) -> usize {
    app.sfx
        .as_ref()
        .map_or(0, |sfx| sfx.grid_display_rows().saturating_sub(1))
}

fn move_vertical(app: &mut App, delta: i32) {
    let max_row = grid_max_row(app);
    let current = app.sfx_ui.grid_row.min(max_row) as i32;
    app.sfx_ui.grid_row = (current + delta).clamp(0, max_row as i32) as usize;
    app.status.clear();
}

fn move_horizontal(app: &mut App, delta: i32) {
    let voices = app.sfx.as_ref().map_or(1, |sfx| sfx.voice_count());
    let max_column = voices.saturating_mul(2).saturating_sub(1) as i32;
    let current = app.sfx_ui.grid_column.min(max_column as usize) as i32;
    let next = (current + delta).clamp(0, max_column) as usize;
    app.sfx_ui.grid_column = next;
    let voice = next / 2;
    if voice != app.sfx_ui.selected_voice {
        select_voice(app, voice);
        app.sfx_ui.grid_column = next;
    }
    app.status.clear();
}

impl App {
    /// Keep the text-pane cursor at the end of the selected voice's text
    /// after an edit regenerates it.
    pub(crate) fn sync_text_cursor(&mut self) {
        let selected = super::editor::selected_voice(self);
        let len = self
            .sfx
            .as_ref()
            .and_then(|sfx| sfx.voice(selected))
            .map_or(0, |text| text.chars().count());
        self.sfx_ui.cursor = len;
    }

    /// Clamp the grid cursor to the active document's rows and voice columns.
    pub(crate) fn clamp_sfx_grid_view(&mut self) {
        let voices = self.sfx.as_ref().map_or(1, |sfx| sfx.voice_count());
        let selected = self.sfx_ui.selected_voice.min(voices.saturating_sub(1));
        self.sfx_ui.selected_voice = selected;
        let max_column = voices.saturating_mul(2).saturating_sub(1);
        self.sfx_ui.grid_column = self.sfx_ui.grid_column.min(max_column);
        if self.sfx_ui.grid_column / 2 != selected {
            self.sfx_ui.grid_column = selected * 2;
        }
        let max_row = self
            .sfx
            .as_ref()
            .map_or(0, |sfx| sfx.grid_display_rows().saturating_sub(1));
        self.sfx_ui.grid_row = self.sfx_ui.grid_row.min(max_row);
        self.sfx_ui.grid_scroll = self.sfx_ui.grid_scroll.min(self.sfx_ui.grid_row);
    }

    /// Adjust the SFX-local note entry octave (`O-1..O9`).
    pub(crate) fn shift_sfx_entry_octave(&mut self, delta: i8) {
        let next = (self.sfx_ui.entry_octave + delta)
            .clamp(crate::sfx::MIN_OCTAVE, crate::sfx::MAX_OCTAVE);
        self.sfx_ui.entry_octave = next;
        self.set_status(format!("oct {next}"));
    }
}
