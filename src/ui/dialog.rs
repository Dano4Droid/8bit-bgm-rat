//! Modal dialogs: the dirty prompt, destructive confirmations and text prompts.
//!
//! A dialog captures all input while it is open; the strip stays visible but its clicks
//! do nothing. Failures keep the dialog and its state so nothing is lost.

use std::fs;

use ratatui::Frame;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Clear, Paragraph};

use super::App;
use super::widgets::{Confirm, ConfirmOutcome, TextField, TextFieldOutcome, centered};
use crate::model::ids::PatternId;
use crate::model::template::Template;
use crate::storage::{save_template, song_path, template_path};

/// The action a dirty prompt is protecting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    Quit,
    New,
    Open(String),
}

/// The destructive file action a confirm dialog protects.
#[allow(clippy::enum_variant_names)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmAction {
    DeleteSong(String),
    DeleteTemplate(String),
    DeletePattern(PatternId),
    GenerateSong,
}

/// The file action a text prompt performs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextAction {
    SaveAs { after: Option<Intent> },
    RenameSong(String),
    RenameTemplate(String),
    NewTemplate,
    RenamePattern(PatternId),
}

/// An open modal dialog.
#[derive(Debug, Clone)]
pub enum Dialog {
    Dirty {
        intent: Intent,
        confirm: Confirm,
    },
    Confirm {
        action: ConfirmAction,
        confirm: Confirm,
    },
    Text {
        title: String,
        field: TextField,
        action: TextAction,
        error: Option<String>,
    },
}

impl Dialog {
    /// The Save / Discard / Cancel prompt.
    pub fn dirty(intent: Intent) -> Self {
        Self::Dirty {
            intent,
            confirm: Confirm::new(
                "Save changes before continuing?",
                &["Save", "Discard", "Cancel"],
            ),
        }
    }

    /// A destructive confirmation with Delete / Cancel.
    pub fn confirm(prompt: impl Into<String>, options: &[&str], action: ConfirmAction) -> Self {
        Self::Confirm {
            action,
            confirm: Confirm::new(prompt, options),
        }
    }

    /// A free-text prompt.
    pub fn text(title: &str, initial: &str, action: TextAction) -> Self {
        Self::Text {
            title: title.to_owned(),
            field: TextField::new(initial),
            action,
            error: None,
        }
    }

    /// A name prompt restricted to the shared name charset.
    pub fn text_name(title: &str, initial: &str, action: TextAction) -> Self {
        Self::Text {
            title: title.to_owned(),
            field: TextField::name(initial),
            action,
            error: None,
        }
    }

    /// A pattern-name prompt: printable ASCII, capped at the shared name limit.
    pub fn text_pattern_name(title: &str, initial: &str, action: TextAction) -> Self {
        Self::Text {
            title: title.to_owned(),
            field: TextField::pattern_name(initial),
            action,
            error: None,
        }
    }

    /// Draw the dialog inside the content area.
    pub fn draw(&self, frame: &mut Frame, area: Rect) {
        match self {
            Self::Dirty { confirm, .. } | Self::Confirm { confirm, .. } => {
                confirm.render(frame, area)
            }
            Self::Text {
                title,
                field,
                error,
                ..
            } => {
                let width = area.width.saturating_sub(10).clamp(24, 60);
                let mut lines = vec![Line::from(format!("> {}_", field.value()))];
                if let Some(error) = error {
                    lines.push(Line::from(error.clone()));
                }
                lines.push(Line::styled(
                    "Enter confirm  Esc cancel",
                    Style::default().add_modifier(Modifier::DIM),
                ));
                // The border adds two rows on top of the content, so an error line
                // must grow the dialog instead of being clipped by it.
                let height = (lines.len() as u16).saturating_add(2).min(area.height);
                let dialog = centered(area, width, height);
                frame.render_widget(Clear, dialog);
                frame.render_widget(
                    Paragraph::new(lines).block(Block::bordered().title(title.clone())),
                    dialog,
                );
            }
        }
    }
}

impl App {
    /// Dispatch one key to the open dialog and close or keep it.
    pub(crate) fn handle_dialog_key(&mut self, key: KeyEvent) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        match &mut dialog {
            Dialog::Dirty { intent, confirm } => match confirm.handle_key(&key) {
                ConfirmOutcome::Confirmed(0) => {
                    let intent = intent.clone();
                    if self.filename.is_some() {
                        let name = self.filename.clone().unwrap_or_default();
                        if !self.save_to(&name, Some(intent)) {
                            self.dialog = Some(dialog);
                        }
                    } else {
                        self.prompt_save_as(Some(intent));
                    }
                }
                ConfirmOutcome::Confirmed(1) => {
                    let intent = intent.clone();
                    self.proceed(intent);
                }
                ConfirmOutcome::Confirmed(_) | ConfirmOutcome::Cancelled => {}
                ConfirmOutcome::Moved => self.dialog = Some(dialog),
            },
            Dialog::Confirm { action, confirm } => match confirm.handle_key(&key) {
                ConfirmOutcome::Confirmed(0) => {
                    let action = action.clone();
                    self.run_confirm(action);
                }
                ConfirmOutcome::Confirmed(_) | ConfirmOutcome::Cancelled => {}
                ConfirmOutcome::Moved => self.dialog = Some(dialog),
            },
            Dialog::Text {
                field,
                action,
                error,
                ..
            } => match field.handle_key(key) {
                TextFieldOutcome::Edited => {
                    if !field.trimmed().is_empty() {
                        *error = None;
                    }
                    self.dialog = Some(dialog);
                }
                TextFieldOutcome::Ignored => {
                    self.dialog = Some(dialog);
                }
                TextFieldOutcome::Cancel => {}
                TextFieldOutcome::Commit => {
                    let action = action.clone();
                    let value = field.trimmed();
                    if !self.commit_text(action, &value) {
                        let message = self
                            .status_message()
                            .map_or_else(|| "cannot continue".to_owned(), str::to_owned);
                        *error = Some(message);
                        self.dialog = Some(dialog);
                    }
                }
            },
        }
    }

    fn run_confirm(&mut self, action: ConfirmAction) {
        match action {
            ConfirmAction::DeleteSong(name) => match fs::remove_file(song_path(&self.dir, &name)) {
                Ok(()) => super::songs::refresh(self),
                Err(error) => self.set_status(format!("cannot delete {name}: {error}")),
            },
            ConfirmAction::DeleteTemplate(name) => {
                match fs::remove_file(template_path(&self.dir, &name)) {
                    Ok(()) => super::configs::refresh(self),
                    Err(error) => self.set_status(format!("cannot delete {name}: {error}")),
                }
            }
            ConfirmAction::DeletePattern(id) => self.delete_pattern_confirmed(id),
            ConfirmAction::GenerateSong => super::generator::run_generate_song(self),
        }
    }

    /// Run a text prompt's action; `false` keeps the dialog for an inline correction.
    fn commit_text(&mut self, action: TextAction, value: &str) -> bool {
        if value.is_empty() {
            self.set_status("enter a name");
            return false;
        }
        match action {
            TextAction::SaveAs { after } => self.save_to(value, after),
            TextAction::RenameSong(old) => {
                if value == old {
                    return true;
                }
                let target = song_path(&self.dir, value);
                if target.exists() {
                    self.set_status(format!("a song named {value} already exists"));
                    return false;
                }
                if let Err(error) = fs::rename(song_path(&self.dir, &old), &target) {
                    self.set_status(format!("cannot rename {old}: {error}"));
                    return false;
                }
                // File actions never mutate the open document, its dirty flag or its name.
                super::songs::refresh(self);
                true
            }
            TextAction::RenameTemplate(old) => {
                if value == old {
                    return true;
                }
                let target = template_path(&self.dir, value);
                if target.exists() {
                    self.set_status(format!("a template named {value} already exists"));
                    return false;
                }
                if let Err(error) = fs::rename(template_path(&self.dir, &old), &target) {
                    self.set_status(format!("cannot rename {old}: {error}"));
                    return false;
                }
                super::configs::refresh(self);
                true
            }
            TextAction::RenamePattern(id) => self.rename_pattern(id, value),
            TextAction::NewTemplate => {
                let path = template_path(&self.dir, value);
                if path.exists() {
                    self.set_status(format!("a template named {value} already exists"));
                    return false;
                }
                let template = Template::new(self.builtin.clone());
                if let Err(error) = save_template(&path, &template) {
                    self.set_status(error.to_string());
                    return false;
                }
                super::configs::refresh(self);
                true
            }
        }
    }
}
