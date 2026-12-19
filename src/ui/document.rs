//! Document actions: open, new, save, save as, and the prompts that protect them.
//!
//! The song file mutations themselves live in the shared operation layer
//! (`super::operations`); the wrappers here own only the UI-only effects —
//! dirty dialogs, tab switches, selection/preview/tracker resets and status
//! text — and delegate every write, binding change and validation to the
//! same operations the API executes.

use super::app::App;
use super::dialog::{Dialog, Intent};
use super::operations::{ConfirmFlags, OperationRequest, execute};
use super::screen::Tab;

impl App {
    /// Load the song named `name` from the working directory.
    ///
    /// Internal callers (the dirty dialog's Discard/Save choices) have
    /// already confirmed, so the operation runs with the discard flag; the
    /// Song-tab switch and session resets stay here as UI effects.
    pub(crate) fn open_song_name(&mut self, name: &str) {
        match execute(
            self,
            OperationRequest::OpenSong {
                name: name.to_owned(),
                flags: ConfirmFlags {
                    discard: true,
                    ..ConfirmFlags::none()
                },
            },
        ) {
            Ok(_) => {
                self.reset_after_song_replaced();
                self.set_tab(Tab::Song);
                self.set_status("Loaded");
            }
            Err(error) => self.set_status(error.message()),
        }
    }

    /// Open the selected Files row, prompting first when the song is dirty.
    pub(crate) fn open_selected_song(&mut self) {
        // Opening a song while an SFX is active is a cross-mode document
        // transition owned by a later ticket; leave the active SFX untouched
        // until then.
        if self.sfx.is_some() {
            return;
        }
        let Some(row) = self
            .files
            .get(self.file_selection)
            .filter(|row| row.kind == super::files::FileKind::Song)
        else {
            return;
        };
        let name = row.name.clone();
        if self.dirty {
            self.dialog = Some(Dialog::dirty(Intent::Open(name)));
        } else {
            self.open_song_name(&name);
        }
    }

    /// Create a new song from the built-ins with preset 0's generator block.
    ///
    /// Callers that must confirm first (`request_new`, the dirty dialog)
    /// already have; the operation clears the binding and dirty state.
    pub(crate) fn new_song(&mut self) {
        match execute(
            self,
            OperationRequest::NewSong {
                flags: ConfirmFlags {
                    discard: true,
                    ..ConfirmFlags::none()
                },
            },
        ) {
            Ok(_) => self.reset_after_song_replaced(),
            Err(error) => self.set_status(error.message()),
        }
    }

    /// The UI-only session resets after the operation layer replaced the
    /// open document: selections, overlays and page state described the old
    /// song and must not leak into the new one.
    pub(crate) fn reset_after_song_replaced(&mut self) {
        self.markers.clear();
        self.held_key = None;
        self.cursor = None;
        self.step_view = None;
        self.tracker = None;
        self.tracker_clipboard = None;
        self.generator = None;
        self.regeneration = None;
        // Latest-generation warnings describe the replaced document; the
        // operation layer's replace_document runs the same hook, so API
        // open/new cannot leave stale UI state either.
        self.clear_for_replacement();
        self.arrangement_selection = 0;
        self.song_focus = super::song::SongPane::Pool;
        self.pool_selection = None;
        self.song_info = false;
        self.library = super::library::LibraryState::default();
        self.preview = None;
        self.selected_tone = None;
        self.selected_instrument = None;
    }

    /// Quit, prompting first when the song is dirty.
    pub(crate) fn request_quit(&mut self) {
        if self.sfx.is_some() {
            self.stop_sfx_playback_for_edit();
            if self.sfx_dirty() {
                self.dialog = Some(Dialog::dirty(Intent::Quit));
            } else {
                self.quit = true;
            }
            return;
        }
        if self.dirty {
            self.dialog = Some(Dialog::dirty(Intent::Quit));
        } else {
            self.quit = true;
        }
    }

    /// New Song: guard the active document, open a fresh untitled song and
    /// activate the Song tab.
    ///
    /// While an SFX is active this runs the dirty-SFX guard and drops the SFX
    /// to fresh music state; in music mode it guards the dirty song.
    pub(crate) fn request_new_song(&mut self) {
        if self.sfx.is_some() {
            self.request_close_sfx();
            return;
        }
        if self.dirty {
            self.dialog = Some(Dialog::dirty(Intent::New));
        } else {
            self.new_song();
            self.set_tab(Tab::Song);
        }
    }

    /// Save the open song, or ask for a name when it has none.
    pub(crate) fn save_song_action(&mut self) {
        let Some(name) = self.filename.clone() else {
            self.prompt_save_as(None);
            return;
        };
        self.save_to(&name, None);
    }

    pub(crate) fn prompt_save_as(&mut self, after: Option<Intent>) {
        let initial = self.filename.clone().unwrap_or_default();
        // Free text as before: the operation validates the committed name,
        // so historically accepted names (dots, non-ASCII) still type here.
        self.dialog = Some(Dialog::text(
            "Save song as",
            &initial,
            super::dialog::TextAction::SaveAs { after },
        ));
    }

    /// The UI follow-up after a successful save through any save path:
    /// report it, then run the intent the dirty dialog was protecting.
    pub(crate) fn finish_save(&mut self, after: Option<Intent>) {
        self.set_status("Saved");
        if let Some(intent) = after {
            self.proceed(intent);
        }
    }

    /// Save the open song under `name` through the save-as operation.
    ///
    /// This is the confirmed-caller seam (the dirty dialog's Save choice
    /// and the plain Save shortcut): the name was explicitly chosen, so the
    /// operation runs with the overwrite flag. The Save As text prompt
    /// instead asks first when the target is another existing file.
    pub(crate) fn save_to(&mut self, name: &str, after: Option<Intent>) -> bool {
        match execute(
            self,
            OperationRequest::SaveSongAs {
                name: name.to_owned(),
                flags: ConfirmFlags {
                    overwrite: true,
                    ..ConfirmFlags::none()
                },
            },
        ) {
            Ok(_) => {
                self.finish_save(after);
                true
            }
            Err(error) => {
                self.set_status(error.message());
                false
            }
        }
    }

    pub(crate) fn proceed(&mut self, intent: Intent) {
        match intent {
            Intent::Quit => self.quit = true,
            Intent::New => {
                self.new_song();
                self.set_tab(Tab::Song);
            }
            Intent::Open(name) => self.open_song_name(&name),
            Intent::EnterSfx => self.enter_sfx(),
            Intent::CloseSfx => self.close_sfx_to_music(),
            Intent::NewSfx => self.new_sfx(),
            Intent::OpenSfx(name) => {
                self.open_sfx_name(&name);
            }
            Intent::ExportSfx => self.export_sfx_action(),
        }
    }

    pub(crate) fn prompt_rename_song(&mut self) {
        let Some(row) = self
            .files
            .get(self.file_selection)
            .filter(|row| row.kind == super::files::FileKind::Song)
        else {
            return;
        };
        let name = row.name.clone();
        self.dialog = Some(Dialog::text_name(
            "Rename song",
            &name,
            super::dialog::TextAction::RenameSong(name.clone()),
        ));
    }

    pub(crate) fn prompt_delete_song(&mut self) {
        let Some(row) = self
            .files
            .get(self.file_selection)
            .filter(|row| row.kind == super::files::FileKind::Song)
        else {
            return;
        };
        self.dialog = Some(Dialog::confirm(
            format!("Delete song {}?", row.name),
            &["Delete", "Cancel"],
            super::dialog::ConfirmAction::DeleteSong(row.name.clone()),
        ));
    }

    pub(crate) fn prompt_new_template(&mut self) {
        self.dialog = Some(Dialog::text(
            "New template name",
            "",
            super::dialog::TextAction::NewTemplate,
        ));
    }

    pub(crate) fn prompt_rename_template(&mut self) {
        let Some(row) = self.templates.get(self.template_selection) else {
            return;
        };
        let name = row.name.clone();
        self.dialog = Some(Dialog::text_name(
            "Rename template",
            &name,
            super::dialog::TextAction::RenameTemplate(name.clone()),
        ));
    }

    /// Write the open song's current library over the selected template.
    /// The selected target is the user's explicit choice, so the
    /// operation runs with the overwrite flag.
    pub(crate) fn save_template_from_song(&mut self) {
        if self.song.is_none() {
            self.set_status("open a song to save its library");
            return;
        }
        let Some(row) = self.templates.get(self.template_selection).cloned() else {
            self.set_status("select a template to write");
            return;
        };
        let name = row.name.clone();
        match execute(
            self,
            OperationRequest::SaveTemplateFromSong {
                name: name.clone(),
                flags: ConfirmFlags {
                    overwrite: true,
                    ..ConfirmFlags::none()
                },
            },
        ) {
            Ok(_) => {
                super::configs::refresh(self);
                self.set_status(format!("Saved template {name}"));
            }
            Err(error) => self.set_status(error.message()),
        }
    }

    /// Apply the selected template's library to the open song after validating every
    /// reference; one undo step restores the previous library.
    pub(crate) fn apply_template_to_song(&mut self) {
        if self.song.is_none() {
            self.set_status("open a song to apply a template");
            return;
        }
        let Some(row) = self.templates.get(self.template_selection).cloned() else {
            self.set_status("select a template to apply");
            return;
        };
        match execute(self, OperationRequest::ApplyTemplate { name: row.name }) {
            Ok(_) => {
                super::library::stop_preview(self);
                self.set_status("Applied template");
            }
            Err(error) => self.set_status(error.message()),
        }
    }

    pub(crate) fn prompt_delete_template(&mut self) {
        let Some(row) = self.templates.get(self.template_selection) else {
            return;
        };
        self.dialog = Some(Dialog::confirm(
            format!("Delete template {}?", row.name),
            &["Delete", "Cancel"],
            super::dialog::ConfirmAction::DeleteTemplate(row.name.clone()),
        ));
    }
}
