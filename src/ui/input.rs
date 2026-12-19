//! Shell input: keys and mouse events dispatched against the latest render.

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use super::app::{ActiveOverlay, App, Control};
use super::chat;
use super::configs;
use super::export;
use super::format::move_selection;
use super::generator;
use super::library;
use super::mouse::{ConfigCommand, ListId, MouseAction, SongCommand};
use super::regeneration;
use super::screen::Tab;
use super::song;
use super::songs;
use super::tracker;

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
        if self.song_info {
            song::info_key(self, key);
            return self.control();
        }
        if self.help_open {
            if matches!(key.code, KeyCode::Esc) || key.code == KeyCode::Char('?') {
                self.help_open = false;
                self.last_strip_note = None;
            } else if key.modifiers.is_empty() && key.code == KeyCode::Down {
                if self.help_page + 1 < self.help_page_count {
                    self.help_page += 1;
                }
            } else if key.modifiers.is_empty() && key.code == KeyCode::Up {
                self.help_page = self.help_page.saturating_sub(1);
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
            if self.active_overlay() == ActiveOverlay::Regeneration
                && key.code == KeyCode::Char('s')
                && !key.modifiers.contains(KeyModifiers::SHIFT)
            {
                regeneration::key(self, key);
                return self.control();
            }
            let mut global = false;
            if let KeyCode::Char(c) = key.code {
                match c.to_ascii_lowercase() {
                    'q' => {
                        global = true;
                        self.request_quit();
                    }
                    's' if key.modifiers.contains(KeyModifiers::SHIFT) => {
                        global = true;
                        self.prompt_save_as(None);
                    }
                    's' => {
                        global = true;
                        self.save_song_action();
                    }
                    'n' => {
                        global = true;
                        self.request_new();
                    }
                    'z' => {
                        global = true;
                        self.undo();
                    }
                    'y' => {
                        global = true;
                        self.redo();
                    }
                    // Some terminals report Ctrl+Shift+X as uppercase X
                    // without the SHIFT flag; accept either encoding.
                    // Chat-only: other tabs fall through to their page keys.
                    'x' if self.tab == Tab::Chat
                        && (key.modifiers.contains(KeyModifiers::SHIFT) || c == 'X') =>
                    {
                        global = true;
                        chat::clear(self);
                    }
                    // The match lowercases, so Shift-reported uppercase
                    // R is accepted too. Chat-only and preempted by the
                    // tracker/generator overlays (their Ctrl+R keeps its
                    // meaning); dialog, song-info and help returned above.
                    'r' if self.chat_owns_input() => {
                        global = true;
                        chat::toggle_disabled(self);
                    }
                    _ => {}
                }
            }
            if !global {
                match self.active_overlay() {
                    ActiveOverlay::Regeneration => {
                        regeneration::key(self, key);
                    }
                    ActiveOverlay::Tracker => {
                        tracker::key(self, key);
                    }
                    ActiveOverlay::Generator => {
                        generator::key(self, key);
                    }
                    ActiveOverlay::Help => {}
                    ActiveOverlay::Page(_) => self.handle_page_key(key),
                }
            }
            return self.control();
        }

        // Chat input focus owns printable keys (including `?`, `[`, `]`)
        // before the shell's help/tab handling; transcript focus declines
        // them so they keep their normal shell meanings.
        if self.chat_owns_input() && chat::key(self, key) {
            return self.control();
        }

        if key.code == KeyCode::Char('?') {
            self.help_open = true;
            self.help_page = 0;
            self.help_page_count = 1;
            self.last_strip_note = None;
            return self.control();
        }
        match self.active_overlay() {
            ActiveOverlay::Regeneration => {
                regeneration::key(self, key);
                return self.control();
            }
            ActiveOverlay::Tracker => {
                tracker::key(self, key);
                return self.control();
            }
            ActiveOverlay::Generator => {
                generator::key(self, key);
                return self.control();
            }
            // Help was handled at the top of `handle_key`; `?` opened it above.
            ActiveOverlay::Help => return self.control(),
            ActiveOverlay::Page(tab) => match key.code {
                // Bare brackets switch main tabs. Shift+[ / Shift+] (reported as
                // `[`/`]` with SHIFT, or as `{`/`}`) must not: on the Library tab
                // they fall through to the Library handler, which owns them.
                KeyCode::Char('[') if !key.modifiers.contains(KeyModifiers::SHIFT) => {
                    self.set_tab(tab.previous())
                }
                KeyCode::Char(']') if !key.modifiers.contains(KeyModifiers::SHIFT) => {
                    self.set_tab(tab.next())
                }
                _ => {
                    self.handle_page_key(key);
                }
            },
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
            Tab::Song => {
                song::key(self, key);
            }
            Tab::Library => {
                library::key(self, key);
            }
            // Chat keys already ran in the focus intercept above; reaching
            // the page key means they declined, so nothing remains to do.
            Tab::Chat => {}
        }
    }

    /// Whether the Chat tab owns input: shown, with no tracker, generator or
    /// regeneration overlay over it. Dialog, song-info and help return
    /// earlier in `handle_key`, so they need no check here.
    fn chat_owns_input(&self) -> bool {
        matches!(self.active_overlay(), ActiveOverlay::Page(Tab::Chat))
    }

    /// Whether a content-area overlay (help, regeneration, tracker, generator)
    /// owns input.
    fn overlay_owns_input(&self) -> bool {
        !matches!(self.active_overlay(), ActiveOverlay::Page(_))
    }

    /// Handle one mouse event against the latest render's registry.
    pub(crate) fn handle_mouse(&mut self, mouse: MouseEvent) {
        if self.dialog.is_some() || self.song_info || self.warnings_open {
            return;
        }
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let column = mouse.column;
                if let Some(action) = self.mouse.action_at(column, mouse.row) {
                    // An overlay fills the content area and owns the tab row with it;
                    // the strip stays live as the shell's shared instrument.
                    if self.overlay_owns_input() && matches!(action, MouseAction::Tab(_)) {
                        return;
                    }
                    self.run_mouse(action, column);
                }
            }
            MouseEventKind::Down(MouseButton::Right) => {
                if let Some(MouseAction::LibraryCell { row, column }) =
                    self.mouse.action_at(mouse.column, mouse.row)
                {
                    library::cell_right_click(self, row, column);
                }
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                if let Some(handle) = self.play_drag {
                    drag_range_handle(self, handle, mouse.column);
                }
            }
            MouseEventKind::Up(_) => {
                self.play_drag = None;
                self.held_key = None;
                self.audio.stop_preview();
            }
            MouseEventKind::ScrollUp => self.wheel(mouse.column, mouse.row, -3),
            MouseEventKind::ScrollDown => self.wheel(mouse.column, mouse.row, 3),
            _ => {}
        }
    }

    fn wheel(&mut self, column: u16, row: u16, delta: i32) {
        if self.help_open {
            // Only the help target pages, one page per event; the list delta
            // magnitude is ignored. Anything else — the strip, or a scroll
            // target left over from before help's first draw — is inert, so
            // the wheel never falls through to a list beneath help. The page
            // count guard mirrors the Up/Down keys, including before the
            // first draw stores a count.
            if matches!(
                self.mouse.wheel_at(column, row),
                Some(MouseAction::Scroll(ListId::Help))
            ) {
                if delta > 0 {
                    if self.help_page + 1 < self.help_page_count {
                        self.help_page += 1;
                    }
                } else if delta < 0 {
                    self.help_page = self.help_page.saturating_sub(1);
                }
            }
            return;
        }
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
            MouseAction::Scroll(ListId::Chat) => chat::scroll_by(self, delta),
            _ => {}
        }
    }

    fn run_mouse(&mut self, action: MouseAction, click_column: u16) {
        match action {
            MouseAction::Tab(tab) => self.set_tab(tab),
            MouseAction::SongRow(index) => {
                self.song_selection = index;
            }
            MouseAction::TemplateRow(index) => {
                self.template_selection = index;
            }
            MouseAction::SongCommand(command) => self.song_command(command),
            MouseAction::ConfigCommand(command) => self.config_command(command),
            MouseAction::Export => export::export(self),
            MouseAction::SongPatternRow(index) => {
                self.song_focus = song::SongPane::Pool;
                self.pool_selection = self
                    .song
                    .as_ref()
                    .and_then(|song| self.cached_song_rows(song).pool_id(index));
            }
            MouseAction::SongSlotRow(index) => {
                self.stop_playback_if_song();
                self.song_focus = song::SongPane::Arrangement;
                self.arrangement_selection = index;
            }
            MouseAction::SongPattern(command) => song::command(self, command),
            MouseAction::PlayRangeTie => {
                self.play_drag = Some(song::PlayDrag::Tie {
                    column: click_column,
                });
            }
            MouseAction::PlayRangeStart => {
                self.play_drag = Some(song::PlayDrag::Handle(song::RangeHandle::Start));
            }
            MouseAction::PlayRangeEnd => {
                self.play_drag = Some(song::PlayDrag::Handle(song::RangeHandle::End));
            }
            MouseAction::StripKey(note) => {
                self.held_key = Some(note);
                self.last_strip_note = Some(note);
                self.audition(note);
            }
            MouseAction::OctaveDown => self.shift_octave(-1),
            MouseAction::OctaveUp => self.shift_octave(1),
            MouseAction::Scroll(_) => {}
            MouseAction::LibrarySubtab(index) => library::subtab_click(self, index),
            MouseAction::LibraryItem(index) => library::item_click(self, index),
            MouseAction::LibraryField(row) => library::field_click(self, row),
            MouseAction::LibraryEntry(index) => library::entry_click(self, index),
            MouseAction::LibraryCell { row, column } => library::cell_click(self, row, column),
            MouseAction::LibraryAction(index) => library::action_click(self, index),
            MouseAction::ChatFocusTranscript => {
                chat::set_focus(self, super::chat::ChatFocus::Transcript)
            }
            MouseAction::ChatFocusSessionId => {
                chat::set_focus(self, super::chat::ChatFocus::SessionId)
            }
            MouseAction::ChatFocusInput => chat::set_focus(self, super::chat::ChatFocus::Input),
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
            ConfigCommand::SaveFromSong => self.save_template_from_song(),
            ConfigCommand::ApplyToSong => self.apply_template_to_song(),
            ConfigCommand::Rename => self.prompt_rename_template(),
            ConfigCommand::Delete => self.prompt_delete_template(),
            ConfigCommand::Refresh => configs::refresh(self),
        }
    }
}

fn drag_range_handle(app: &mut App, drag: song::PlayDrag, column: u16) {
    let Some((rect, len)) = app.range_strip else {
        return;
    };
    if rect.width == 0 || len == 0 {
        return;
    }
    let handle = match drag {
        song::PlayDrag::Handle(handle) => handle,
        song::PlayDrag::Tie { column: from } if column > from => song::RangeHandle::End,
        song::PlayDrag::Tie { column: from } if column < from => song::RangeHandle::Start,
        song::PlayDrag::Tie { .. } => return,
    };
    let offset = column.saturating_sub(rect.x) as usize;
    let slot = (offset * len / usize::from(rect.width)).min(len - 1);
    match handle {
        song::RangeHandle::Start => app.set_play_start(slot),
        song::RangeHandle::End => app.set_play_end(slot),
    }
}
