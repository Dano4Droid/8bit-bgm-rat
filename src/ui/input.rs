//! Shell input: keyboard dispatch against the latest render.
//!
//! Mouse dispatch lives in [`super::mouse_input`]. Key dispatch is layered so
//! the active tab owns its page keys instead of a global SFX early return:
//! top-level guards → command-cell overlay → document-level shortcuts by
//! active document kind → active-tab handler.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::app::{ActiveOverlay, App, Control};
use super::chat;
use super::configs;
use super::export;
use super::files;
use super::generator;
use super::library;
use super::regeneration;
use super::screen::Tab;
use super::song;
use super::tracker;

impl App {
    /// Handle one key press.
    pub fn handle_key(&mut self, key: KeyEvent) -> Control {
        if key.kind == KeyEventKind::Release {
            return Control::Continue;
        }
        // 1. Top-level precedence guards.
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

        // 2. The SFX command-cell overlay keeps its own key capture while its
        // tab is active; switching to Files hands keys back to Files.
        if self.sfx.is_some() && self.tab == Tab::Sfx && self.sfx_ui.command_editor.is_some() {
            super::sfx::command_key(self, key);
            return self.control();
        }

        // 3. Document-level shortcuts selected by the active document kind.
        if self.sfx.is_some() {
            let picker_captures = self.tab == Tab::Sfx && self.sfx_ui.picker.is_some();
            if self.sfx_document_key(key, picker_captures) {
                return self.control();
            }
            // 4. SFX-active active-tab handling: only SFX and Files are enabled.
            if self.tab == Tab::Files {
                self.files_tab_key(key);
            } else if self.tab == Tab::Sfx {
                super::sfx::key(self, key);
            }
            return self.control();
        }

        if self.music_document_key(key) {
            return self.control();
        }

        // Chat input focus owns printable keys (including `?`, `[`, `]`)
        // before the shell's help/tab handling; transcript focus declines
        // them so they keep their normal shell meanings.
        if self.chat_owns_input() && chat::key(self, key) {
            return self.control();
        }

        if key.code == KeyCode::Char('?') {
            self.open_help_overlay();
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
            ActiveOverlay::Page(_) => match key.code {
                // Bare brackets switch main tabs. Shift+[ / Shift+] (reported as
                // `[`/`]` with SHIFT, or as `{`/`}`) must not: on the Library tab
                // they fall through to the Library handler, which owns them.
                KeyCode::Char('[') if !key.modifiers.contains(KeyModifiers::SHIFT) => {
                    self.cycle_tab(false)
                }
                KeyCode::Char(']') if !key.modifiers.contains(KeyModifiers::SHIFT) => {
                    self.cycle_tab(true)
                }
                _ => {
                    self.handle_page_key(key);
                }
            },
        }
        self.control()
    }

    /// Music-mode document-level shortcut layer: existing music shortcuts
    /// (input octave, quit/save/new/undo/redo, Chat's chords) plus the
    /// existing modified-key dispatch into overlays and pages.
    fn music_document_key(&mut self, key: KeyEvent) -> bool {
        if key.modifiers.contains(KeyModifiers::ALT) {
            match key.code {
                KeyCode::Left => self.shift_octave(-1),
                KeyCode::Right => self.shift_octave(1),
                _ => {}
            }
            return true;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) {
            let mut global = false;
            if let KeyCode::Char(c) = key.code {
                match c.to_ascii_lowercase() {
                    'q' => {
                        global = true;
                        self.request_quit();
                    }
                    's' => {
                        let overlay_toggle = regeneration::handles_seed_toggle(self, key);
                        if overlay_toggle {
                            global = true;
                            regeneration::key(self, key);
                        } else if key.modifiers.contains(KeyModifiers::SHIFT) {
                            global = true;
                            self.prompt_save_as(None);
                        } else {
                            global = true;
                            self.save_song_action();
                        }
                    }
                    'n' => {
                        global = true;
                        self.request_new_song();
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
            return true;
        }
        false
    }

    /// SFX-document document-level shortcut layer; runs on either enabled tab
    /// (SFX or Files) while an SFX is active. Quit stays global even while the
    /// legacy Open picker captures the SFX tab (the picker is removed later).
    fn sfx_document_key(&mut self, key: KeyEvent, picker_captures: bool) -> bool {
        if !key.modifiers.contains(KeyModifiers::CONTROL) {
            return false;
        }
        let KeyCode::Char(character) = key.code else {
            return false;
        };
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let lower = character.to_ascii_lowercase();
        if lower == 'q' {
            self.request_quit();
            return true;
        }
        if picker_captures {
            return false;
        }
        match lower {
            's' => {
                if shift || character == 'S' {
                    self.prompt_sfx_save_as(None);
                } else {
                    self.save_sfx_action(None);
                }
            }
            'n' => self.request_new_sfx(),
            'w' => self.request_close_sfx(),
            'z' => self.sfx_undo_action(),
            'y' => self.sfx_redo_action(),
            'e' => self.export_sfx_action(),
            _ => return false,
        }
        true
    }

    /// Files-tab keys while an SFX is active: shell keys (`?`, enabled-tab
    /// cycling) and the Files page keys, without triggering SFX editor actions.
    fn files_tab_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL)
            || key.modifiers.contains(KeyModifiers::ALT)
        {
            return;
        }
        if key.code == KeyCode::Char('?') {
            self.open_help_overlay();
            return;
        }
        match key.code {
            KeyCode::Char('[') if !key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.cycle_tab(false)
            }
            KeyCode::Char(']') if !key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.cycle_tab(true)
            }
            _ => {
                files::key(self, key);
            }
        }
    }

    /// Open the help overlay on its first page.
    pub(crate) fn open_help_overlay(&mut self) {
        self.help_open = true;
        self.help_page = 0;
        self.help_page_count = 1;
        self.last_strip_note = None;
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
            Tab::Files => {
                files::key(self, key);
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
            // SFX is dispatched by the SFX-active layer, never as a music page.
            Tab::Sfx => {}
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
    pub(crate) fn overlay_owns_input(&self) -> bool {
        !matches!(self.active_overlay(), ActiveOverlay::Page(_))
    }
}
