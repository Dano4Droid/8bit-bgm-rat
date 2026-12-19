//! SFX unified snapshot undo/redo actions.

use super::super::app::App;

impl App {
    /// Close an open typing group (focus or voice switches).
    pub(crate) fn close_sfx_typing_group(&mut self) {
        if let Some(sfx) = self.sfx.as_mut() {
            sfx.close_typing_group();
        }
    }

    /// Stop SFX playback before an edit, undo or redo when audio is running.
    pub(crate) fn stop_sfx_playback_for_edit(&mut self) {
        if self.sfx.is_some() {
            if self.is_playing() {
                self.stop_sfx_playback();
            } else {
                self.step_view = None;
                self.markers.clear();
            }
        } else if self.is_playing() {
            self.stop_transport();
        }
    }

    /// Undo the active SFX snapshot regardless of focus.
    pub(crate) fn sfx_undo_action(&mut self) {
        self.stop_sfx_playback_for_edit();
        let Some(sfx) = self.sfx.as_mut() else {
            return;
        };
        match sfx.undo() {
            Ok(()) => {
                self.clamp_sfx_view();
                self.set_status("Undone");
            }
            Err(error) => self.set_status(error.message()),
        }
    }

    /// Redo the active SFX snapshot regardless of focus.
    pub(crate) fn sfx_redo_action(&mut self) {
        self.stop_sfx_playback_for_edit();
        let Some(sfx) = self.sfx.as_mut() else {
            return;
        };
        match sfx.redo() {
            Ok(()) => {
                self.clamp_sfx_view();
                self.set_status("Redone");
            }
            Err(error) => self.set_status(error.message()),
        }
    }

    /// Keep the selected voice, text cursor and grid cursor inside the
    /// restored document.
    fn clamp_sfx_view(&mut self) {
        let count = self.sfx.as_ref().map_or(1, |sfx| sfx.voice_count());
        let selected = self.sfx_ui.selected_voice.min(count.saturating_sub(1));
        self.sfx_ui.selected_voice = selected;
        let len = self
            .sfx
            .as_ref()
            .and_then(|sfx| sfx.voice(selected))
            .map_or(0, |text| text.chars().count());
        self.sfx_ui.cursor = self.sfx_ui.cursor.min(len);
        self.clamp_sfx_grid_view();
    }
}
