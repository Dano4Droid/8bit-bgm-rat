//! SFX picker overlay state and saved-file actions.

use super::super::app::App;
use super::super::dialog::{ConfirmAction, Dialog, TextAction};
use super::SfxPicker;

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
        let active = self.sfx.as_ref().is_some_and(|sfx| {
            sfx.filename()
                .is_some_and(|bound| bound.eq_ignore_ascii_case(&name))
        });
        if active {
            self.stop_sfx_playback_for_edit();
        }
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
        let active = self.sfx.as_ref().is_some_and(|sfx| {
            sfx.filename()
                .is_some_and(|bound| bound.eq_ignore_ascii_case(&name))
        });
        if active {
            self.stop_sfx_playback_for_edit();
        }
        self.dialog = Some(Dialog::confirm(
            format!("Delete SFX {name}?"),
            &["Delete", "Cancel"],
            ConfirmAction::DeleteSfx(name),
        ));
    }

    /// Apply a committed SFX rename prompt, refreshing the picker and
    /// reporting the success or refusal.
    pub(crate) fn rename_sfx_file(&mut self, old: &str, new: &str) -> bool {
        let active_old = self.sfx.as_ref().is_some_and(|sfx| {
            sfx.filename()
                .is_some_and(|bound| bound.eq_ignore_ascii_case(old))
        });
        if active_old {
            self.stop_sfx_playback_for_edit();
        }
        let result = match self.sfx.as_mut() {
            Some(sfx) if active_old => sfx.rename_active(new, false),
            Some(sfx) => sfx.rename(old, new, false).map(|_| ()),
            None => {
                self.set_status("no SFX is active");
                return false;
            }
        };
        match result {
            Ok(()) => {
                if active_old {
                    self.stop_sfx_playback_for_edit();
                }
                if self.refresh_sfx_picker(Some(new)) {
                    self.set_status(format!("Renamed SFX {old} to {new}"));
                }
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
        let active = self.sfx.as_ref().is_some_and(|sfx| {
            sfx.filename()
                .is_some_and(|bound| bound.eq_ignore_ascii_case(name))
        });
        if active {
            self.stop_sfx_playback_for_edit();
        }
        let result = match self.sfx.as_mut() {
            Some(sfx) => sfx.delete(name, true),
            None => {
                self.set_status("no SFX is active");
                return false;
            }
        };
        match result {
            Ok(()) => {
                if active {
                    self.stop_sfx_playback_for_edit();
                }
                if self.refresh_sfx_picker(None) {
                    self.set_status(format!("Deleted SFX {name}"));
                }
                true
            }
            Err(error) => {
                self.set_status(error.message());
                false
            }
        }
    }

    /// Load the saved SFX `name` into the active service. Failure leaves the
    /// current document, binding, dirty flag and picker untouched.
    pub(crate) fn open_sfx_name(&mut self, name: &str) -> bool {
        if self.sfx.is_none() {
            return false;
        }
        self.stop_sfx_playback_for_edit();
        let Some(sfx) = self.sfx.as_mut() else {
            return false;
        };
        match sfx.open_into(name) {
            Ok(()) => {
                self.stop_sfx_playback_for_edit();
                self.sfx_ui.reset_document();
                let length = self
                    .sfx
                    .as_ref()
                    .and_then(|sfx| sfx.voice(0))
                    .map_or(0, |text| text.chars().count());
                self.sfx_ui.cursor = length;
                self.set_status(format!("Loaded {name}"));
                true
            }
            Err(error) => {
                self.set_status(error.message());
                false
            }
        }
    }
}
