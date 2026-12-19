//! SFX picker overlay state and saved-file actions.

use super::super::app::App;
use super::super::dialog::{ConfirmAction, Dialog, TextAction};
use super::super::files;
use super::super::screen::Tab;
use super::SfxPicker;
use crate::sfx::SfxService;

impl App {
    /// Open the saved-SFX picker overlay (browsing never guards).
    pub(crate) fn open_sfx_picker(&mut self) {
        let Some(sfx) = self.sfx.as_ref() else {
            return;
        };
        match sfx.list() {
            Ok(entries) => {
                self.sfx_ui.picker = Some(SfxPicker::new(entries));
                self.close_sfx_typing_group();
                self.status.clear();
            }
            Err(error) => self.set_status(error.message()),
        }
    }

    /// Reload the picker list after rename/delete/refresh, keeping selection
    /// on `prefer` when it still exists and clamping otherwise. Returns
    /// whether the list scan succeeded; a failure surfaces in the status line.
    pub(crate) fn refresh_sfx_picker(&mut self, prefer: Option<&str>) -> bool {
        let Some(sfx) = self.sfx.as_ref() else {
            return false;
        };
        let entries = match sfx.list() {
            Ok(entries) => entries,
            Err(error) => {
                self.set_status(error.message());
                return false;
            }
        };
        let Some(picker) = self.sfx_ui.picker.as_mut() else {
            return true;
        };
        let previous = picker.selection;
        picker.entries = entries;
        let last = picker.entries.len().saturating_sub(1);
        picker.selection = prefer
            .and_then(|name| {
                picker
                    .entries
                    .iter()
                    .position(|entry| entry.name.eq_ignore_ascii_case(name))
            })
            .unwrap_or_else(|| previous.min(last));
        true
    }

    /// Prompt to rename the picker's selected saved SFX.
    pub(crate) fn prompt_rename_picker_sfx(&mut self) {
        let Some(name) = self
            .sfx_ui
            .picker
            .as_ref()
            .and_then(SfxPicker::selected_name)
            .map(str::to_owned)
        else {
            self.set_status("no SFX to rename");
            return;
        };
        self.stop_if_active_name(&name);
        let action = TextAction::RenameSfx(name.clone());
        self.dialog = Some(Dialog::text("Rename SFX", &name, action));
    }

    /// Prompt to rename the active saved SFX; untitled SFXs say `save first`.
    pub(crate) fn prompt_rename_active_sfx(&mut self) {
        let Some(name) = self
            .sfx
            .as_ref()
            .and_then(|sfx| sfx.filename().map(str::to_owned))
        else {
            self.set_status("save first");
            return;
        };
        self.stop_sfx_playback_for_edit();
        let action = TextAction::RenameSfx(name.clone());
        self.dialog = Some(Dialog::text("Rename SFX", &name, action));
    }

    /// Prompt to delete the picker's selected saved SFX. Browsing/deleting
    /// never guards the active dirty document; only loading a file does.
    pub(crate) fn prompt_delete_picker_sfx(&mut self) {
        let Some(name) = self
            .sfx_ui
            .picker
            .as_ref()
            .and_then(SfxPicker::selected_name)
            .map(str::to_owned)
        else {
            self.set_status("no SFX to delete");
            return;
        };
        self.stop_if_active_name(&name);
        self.dialog = Some(Dialog::confirm(
            format!("Delete SFX {name}?"),
            &["Delete", "Cancel"],
            ConfirmAction::DeleteSfx(name),
        ));
    }

    /// Apply a committed SFX rename prompt, refreshing the picker and
    /// reporting the success or refusal.
    pub(crate) fn rename_sfx_file(&mut self, old: &str, new: &str) -> bool {
        let active_old = self.sfx_name_is_active(old);
        if active_old {
            self.stop_sfx_playback_for_edit();
        }
        let result = match self.sfx.as_mut() {
            Some(sfx) if active_old => sfx.rename_active(new, false),
            Some(sfx) => sfx.rename(old, new, false).map(|_| ()),
            None => SfxService::rename_workspace(&self.dir, old, new, false).map(|_| ()),
        };
        match result {
            Ok(()) => {
                self.set_status(format!("Renamed SFX {old} to {new}"));
                if self.sfx_ui.picker.is_some() {
                    self.refresh_sfx_picker(Some(new));
                }
                files::refresh_with_selection(self, Some((files::FileKind::Sfx, new)));
                true
            }
            Err(error) => {
                self.set_status(error.message());
                false
            }
        }
    }

    /// Apply a confirmed SFX delete, refreshing the picker and reporting the
    /// outcome.
    pub(crate) fn delete_sfx_file(&mut self, name: &str) -> bool {
        if self.sfx_name_is_active(name) {
            self.stop_sfx_playback_for_edit();
        }
        let result = match self.sfx.as_mut() {
            Some(sfx) => sfx.delete(name, true),
            None => SfxService::delete_workspace(&self.dir, name, true),
        };
        match result {
            Ok(()) => {
                self.set_status(format!("Deleted SFX {name}"));
                if self.sfx_ui.picker.is_some() {
                    self.refresh_sfx_picker(None);
                }
                files::refresh(self);
                true
            }
            Err(error) => {
                self.set_status(error.message());
                false
            }
        }
    }

    /// Whether the active document is bound to `name` (case-insensitive).
    fn sfx_name_is_active(&self, name: &str) -> bool {
        self.sfx.as_ref().is_some_and(|sfx| {
            sfx.filename()
                .is_some_and(|bound| bound.eq_ignore_ascii_case(name))
        })
    }

    pub(crate) fn stop_if_active_name(&mut self, name: &str) {
        if self.sfx_name_is_active(name) {
            self.stop_sfx_playback_for_edit();
        }
    }

    /// Open the saved SFX `name` into SFX mode. With a song active the song
    /// is guarded/handled by the caller; the SFX is loaded and validated
    /// before the song or active SFX is dropped or replaced. Failure leaves
    /// the current document, binding, dirty flag, view state and picker
    /// untouched and shows the error status.
    pub(crate) fn open_sfx_name(&mut self, name: &str) -> bool {
        let loaded = match SfxService::open(&self.dir, name) {
            Ok(service) => service,
            Err(error) => {
                self.set_status(error.message());
                return false;
            }
        };
        if self.sfx.is_none() {
            self.enter_sfx_with_service(loaded);
            self.set_status(format!("Loaded {name}"));
            return true;
        }
        self.stop_sfx_playback_for_edit();
        self.sfx = Some(loaded);
        self.sfx_ui.reset_document();
        self.sync_text_cursor();
        self.set_tab(Tab::Sfx);
        super::super::files::refresh(self);
        self.set_status(format!("Loaded {name}"));
        true
    }
}
