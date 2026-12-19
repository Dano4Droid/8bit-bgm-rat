//! Bracketed-paste dispatch: route pasted text into the focused editable surface.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::app::{ActiveOverlay, App};
use super::chat::ChatFocus;
use super::dialog::{Dialog, TextAction};
use super::screen::Tab;
use super::widgets::TextFieldOutcome;
use super::{generator, library, regeneration, tracker};

impl App {
    /// Feed one terminal bracketed-paste payload into the focused editable
    /// surface using that surface's existing insertion and filtering rules.
    /// Non-text, unfocused and read-only surfaces ignore paste unchanged.
    pub fn handle_paste(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if self.dialog.is_some() {
            paste_dialog(self, text);
            return;
        }
        if self.song_info || self.help_open {
            return;
        }
        if self.sfx.is_some() {
            if self.tab == Tab::Sfx {
                super::sfx::paste(self, text);
            }
            return;
        }
        if matches!(self.active_overlay(), ActiveOverlay::Page(Tab::Chat)) {
            paste_chat(self, text);
            return;
        }
        match self.active_overlay() {
            ActiveOverlay::Regeneration => paste_digits(self, text, regeneration::key),
            ActiveOverlay::Tracker => {
                tracker::paste(self, text);
            }
            ActiveOverlay::Generator => paste_digits(self, text, generator::key),
            ActiveOverlay::Page(Tab::Library) => {
                library::paste(self, text);
            }
            ActiveOverlay::Help | ActiveOverlay::Page(_) => {}
        }
    }
}

/// Text prompts keep their field's charset, length cap and inline-error rule.
fn paste_dialog(app: &mut App, text: &str) {
    let Some(Dialog::Text {
        field,
        error,
        action,
        ..
    }) = app.dialog.as_mut()
    else {
        return;
    };
    let inserted = if matches!(action, TextAction::SfxTempo) {
        let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            return;
        }
        field.insert_str(&digits)
    } else {
        field.insert_str(text)
    };
    if inserted == TextFieldOutcome::Edited && !field.trimmed().is_empty() {
        *error = None;
    }
}

/// Chat routes paste to whichever text box holds focus; the transcript ignores it.
fn paste_chat(app: &mut App, text: &str) {
    match app.chat.focus {
        ChatFocus::Input => {
            app.chat.input.insert_str(text);
        }
        ChatFocus::SessionId => {
            if super::chat::session_box::session_editable(app) {
                app.chat.session_id_input.insert_str(text);
            }
        }
        ChatFocus::Neutral | ChatFocus::Transcript => {}
    }
}

/// Numeric-only overlays accept digit characters through their existing key handler.
fn paste_digits(app: &mut App, text: &str, mut key: impl FnMut(&mut App, KeyEvent) -> bool) {
    for character in text.chars().filter(|c| c.is_ascii_digit()) {
        key(
            app,
            KeyEvent::new(KeyCode::Char(character), KeyModifiers::NONE),
        );
    }
}
