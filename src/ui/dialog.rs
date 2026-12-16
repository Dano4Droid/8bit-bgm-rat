//! Modal dialogs: the dirty prompt, destructive confirmations and text prompts.
//!
//! A dialog captures all input while it is open; the strip stays visible but its clicks
//! do nothing. Failures keep the dialog and its state so nothing is lost.

use ratatui::Frame;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Clear, Paragraph};

use super::App;
use super::operations::{ConfirmFlags, OperationError, OperationRequest, execute};
use super::widgets::{Confirm, ConfirmOutcome, TextField, TextFieldOutcome, centered};
use crate::model::ids::PatternId;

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
    /// Save As chose a name that already exists (and is not the bound name);
    /// confirming runs the save-as operation with the overwrite flag.
    OverwriteSongAs {
        name: String,
        after: Option<Intent>,
    },
    DeleteTemplate(String),
    DeletePattern(PatternId),
    GenerateSong,
    /// Clear chat confirmed the reset of the bound song's history sidecar.
    ClearChat,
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
            ConfirmAction::DeleteSong(name) => {
                match execute(
                    self,
                    OperationRequest::DeleteSong {
                        name,
                        flags: ConfirmFlags::confirmed(),
                    },
                ) {
                    Ok(_) => super::songs::refresh(self),
                    Err(error) => self.set_status(error.message()),
                }
            }
            ConfirmAction::OverwriteSongAs { name, after } => {
                match execute(
                    self,
                    OperationRequest::SaveSongAs {
                        name,
                        flags: ConfirmFlags {
                            overwrite: true,
                            ..ConfirmFlags::none()
                        },
                    },
                ) {
                    Ok(_) => self.finish_save(after),
                    Err(error) => self.set_status(error.message()),
                }
            }
            ConfirmAction::DeleteTemplate(name) => {
                match execute(
                    self,
                    OperationRequest::DeleteTemplate {
                        name,
                        flags: ConfirmFlags::confirmed(),
                    },
                ) {
                    Ok(_) => super::configs::refresh(self),
                    Err(error) => self.set_status(error.message()),
                }
            }
            ConfirmAction::DeletePattern(id) => self.delete_pattern_confirmed(id),
            ConfirmAction::GenerateSong => super::generator::run_generate_song(self),
            ConfirmAction::ClearChat => super::chat::clear_confirmed(self),
        }
    }

    /// Run a text prompt's action; `false` keeps the dialog for an inline correction.
    fn commit_text(&mut self, action: TextAction, value: &str) -> bool {
        if value.is_empty() {
            self.set_status("enter a name");
            return false;
        }
        match action {
            TextAction::SaveAs { after } => {
                // No overwrite flag yet: an existing target raises the
                // confirm dialog instead of being silently replaced. The
                // dialog takes over from this text prompt on confirmation.
                match execute(
                    self,
                    OperationRequest::SaveSongAs {
                        name: value.to_owned(),
                        flags: ConfirmFlags::none(),
                    },
                ) {
                    Ok(_) => {
                        self.finish_save(after);
                        true
                    }
                    Err(OperationError::ConfirmationNeeded { .. }) => {
                        self.dialog = Some(Dialog::confirm(
                            format!("Overwrite existing song {value}?"),
                            &["Overwrite", "Cancel"],
                            ConfirmAction::OverwriteSongAs {
                                name: value.to_owned(),
                                after,
                            },
                        ));
                        true
                    }
                    Err(error) => {
                        self.set_status(error.message());
                        false
                    }
                }
            }
            TextAction::RenameSong(old) => {
                // The operation owns the file move and the open-song binding
                // update; an existing target refuses inline, as before.
                match execute(
                    self,
                    OperationRequest::RenameSong {
                        name: old,
                        new_name: value.to_owned(),
                        flags: ConfirmFlags::none(),
                    },
                ) {
                    Ok(_) => {
                        super::songs::refresh(self);
                        true
                    }
                    Err(error) => {
                        self.set_status(error.message());
                        false
                    }
                }
            }
            TextAction::RenameTemplate(old) => {
                // No overwrite flag: an existing target refuses inline with
                // the operation's refusal message, keeping the prompt open.
                match execute(
                    self,
                    OperationRequest::RenameTemplate {
                        name: old,
                        new_name: value.to_owned(),
                        flags: ConfirmFlags::none(),
                    },
                ) {
                    Ok(_) => {
                        super::configs::refresh(self);
                        true
                    }
                    Err(error) => {
                        self.set_status(error.message());
                        false
                    }
                }
            }
            TextAction::RenamePattern(id) => self.rename_pattern(id, value),
            TextAction::NewTemplate => {
                // No overwrite flag: an existing name refuses inline with
                // the operation's refusal message, keeping the prompt open.
                match execute(
                    self,
                    OperationRequest::CreateTemplate {
                        name: value.to_owned(),
                        flags: ConfirmFlags::none(),
                    },
                ) {
                    Ok(_) => {
                        super::configs::refresh(self);
                        true
                    }
                    Err(error) => {
                        self.set_status(error.message());
                        false
                    }
                }
            }
        }
    }
}
