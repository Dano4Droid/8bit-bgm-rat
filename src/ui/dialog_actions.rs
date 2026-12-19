//! Dialog action dispatch: confirmations and text-prompt commits.

use super::app::App;
use super::dialog::{ConfirmAction, Dialog, TextAction};
use super::operations::{ConfirmFlags, OperationError, OperationRequest, execute};

impl App {
    pub(crate) fn run_confirm(&mut self, action: ConfirmAction) {
        match action {
            ConfirmAction::DeleteSong(name) => {
                match execute(
                    self,
                    OperationRequest::DeleteSong {
                        name,
                        flags: ConfirmFlags::confirmed(),
                    },
                ) {
                    Ok(_) => super::files::refresh(self),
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
            ConfirmAction::DeleteSfx(name) => {
                self.delete_sfx_file(&name);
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
            ConfirmAction::OverwriteSfxAs { name, after } => {
                let result = match self.sfx.as_mut() {
                    Some(sfx) => sfx.save_as(&name, true),
                    None => return,
                };
                match result {
                    Ok(()) => self.finish_sfx_save(after),
                    Err(error) => self.set_status(error.message()),
                }
            }
        }
    }

    /// Run a text prompt's action; `false` keeps the dialog for an inline correction.
    pub(crate) fn commit_text(&mut self, action: TextAction, value: &str) -> bool {
        if value.is_empty() && !matches!(action, TextAction::SfxTempo) {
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
                        super::files::refresh_with_selection(
                            self,
                            Some((super::files::FileKind::Song, value)),
                        );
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
            TextAction::RenameSfx(old) => self.rename_sfx_file(&old, value),
            TextAction::SfxTempo => self.commit_sfx_tempo(value),
            TextAction::SaveSfxAs { after } => {
                let result = match self.sfx.as_mut() {
                    Some(sfx) => sfx.save_as(value, false),
                    None => {
                        self.set_status("no SFX is active");
                        return false;
                    }
                };
                match result {
                    Ok(()) => {
                        self.finish_sfx_save(after);
                        true
                    }
                    Err(crate::sfx::SfxError::ConfirmationNeeded { .. }) => {
                        self.dialog = Some(Dialog::confirm(
                            format!("Overwrite existing SFX {value}?"),
                            &["Overwrite", "Cancel"],
                            ConfirmAction::OverwriteSfxAs {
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
        }
    }
}
