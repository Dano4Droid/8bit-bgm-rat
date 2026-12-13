//! Shell input: keys and mouse events dispatched against the latest render.

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use super::app::{App, Control};
use super::configs;
use super::export;
use super::format::move_selection;
use super::mouse::{ConfigCommand, ListId, MouseAction, SongCommand};
use super::screen::Tab;
use super::songs;

impl App {
    /// Handle one key press.
    pub fn handle_key(&mut self, key: KeyEvent) -> Control {
        if key.kind == KeyEventKind::Release {
            return Control::Continue;
        }
        if self.dialog.is_some() {
            self.handle_dialog_key(key);
            return self.control();
        }
        if self.help_open {
            if matches!(key.code, KeyCode::Esc) || key.code == KeyCode::Char('?') {
                self.help_open = false;
            }
            return Control::Continue;
        }

        if key.modifiers.contains(KeyModifiers::ALT) {
            match key.code {
                KeyCode::Left => self.shift_octave(-1),
                KeyCode::Right => self.shift_octave(1),
                _ => {}
            }
            return self.control();
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if let KeyCode::Char(c) = key.code {
                match c.to_ascii_lowercase() {
                    'q' => self.request_quit(),
                    's' if key.modifiers.contains(KeyModifiers::SHIFT) => self.prompt_save_as(None),
                    's' => self.save_song_action(),
                    'n' => self.request_new(),
                    _ => {}
                }
            }
            return self.control();
        }

        match key.code {
            KeyCode::Char('[') => self.tab = self.tab.previous(),
            KeyCode::Char(']') => self.tab = self.tab.next(),
            KeyCode::Char('?') => self.help_open = true,
            KeyCode::Esc => {}
            _ => {
                self.handle_page_key(key);
            }
        }
        self.control()
    }

    fn control(&self) -> Control {
        if self.quit {
            Control::Quit
        } else {
            Control::Continue
        }
    }

    fn handle_page_key(&mut self, key: KeyEvent) {
        match self.tab {
            Tab::Songs => {
                songs::key(self, key);
            }
            Tab::Configs => {
                configs::key(self, key);
            }
            Tab::Export => {
                export::key(self, key);
            }
            Tab::Song | Tab::Library => {}
        }
    }

    /// Handle one mouse event against the latest render's registry.
    pub(crate) fn handle_mouse(&mut self, mouse: MouseEvent) {
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if self.dialog.is_some() {
                    return;
                }
                if let Some(action) = self.mouse.action_at(mouse.column, mouse.row) {
                    self.run_mouse(action);
                }
            }
            MouseEventKind::Up(_) => {
                self.held_key = None;
                self.audio.stop_preview();
            }
            MouseEventKind::ScrollUp => self.wheel(mouse.column, mouse.row, -3),
            MouseEventKind::ScrollDown => self.wheel(mouse.column, mouse.row, 3),
            _ => {}
        }
    }

    fn wheel(&mut self, column: u16, row: u16, delta: i32) {
        let Some(action) = self.mouse.wheel_at(column, row) else {
            return;
        };
        match action {
            MouseAction::Scroll(ListId::Songs) => {
                move_selection(&mut self.song_selection, self.songs.len(), delta)
            }
            MouseAction::Scroll(ListId::Templates) => {
                move_selection(&mut self.template_selection, self.templates.len(), delta)
            }
            _ => {}
        }
    }

    fn run_mouse(&mut self, action: MouseAction) {
        match action {
            MouseAction::Tab(tab) => self.tab = tab,
            MouseAction::SongRow(index) => {
                self.song_selection = index;
            }
            MouseAction::TemplateRow(index) => {
                self.template_selection = index;
            }
            MouseAction::SongCommand(command) => self.song_command(command),
            MouseAction::ConfigCommand(command) => self.config_command(command),
            MouseAction::Export => export::export(self),
            MouseAction::StripKey(note) => {
                self.held_key = Some(note);
                self.last_strip_note = Some(note);
                self.audition(note);
            }
            MouseAction::OctaveDown => self.shift_octave(-1),
            MouseAction::OctaveUp => self.shift_octave(1),
            MouseAction::Scroll(_) => {}
        }
    }

    fn song_command(&mut self, command: SongCommand) {
        match command {
            SongCommand::New => self.request_new(),
            SongCommand::Open => self.open_selected_song(),
            SongCommand::Save => self.save_song_action(),
            SongCommand::SaveAs => self.prompt_save_as(None),
            SongCommand::Rename => self.prompt_rename_song(),
            SongCommand::Delete => self.prompt_delete_song(),
            SongCommand::Refresh => songs::refresh(self),
        }
    }

    fn config_command(&mut self, command: ConfigCommand) {
        match command {
            ConfigCommand::New => self.prompt_new_template(),
            ConfigCommand::Rename => self.prompt_rename_template(),
            ConfigCommand::Delete => self.prompt_delete_template(),
            ConfigCommand::Refresh => configs::refresh(self),
        }
    }
}
