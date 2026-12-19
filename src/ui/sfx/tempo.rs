//! SFX shared-tempo editor: Ctrl+B or header click opens a numeric prompt,
//! validates valid Pyxel texts and commits one undoable normalization edit.

use super::super::app::App;
use super::super::dialog::{Dialog, TextAction};
use crate::sfx::SharedTempo;

impl App {
    /// Open the shared-tempo prompt preloaded with the agreed tempo when
    /// content voices agree.
    pub(crate) fn open_sfx_tempo_editor(&mut self) {
        if self.sfx_ui.command_editor.is_some() || self.sfx_ui.picker.is_some() {
            return;
        }
        let Some(sfx) = self.sfx.as_ref() else {
            return;
        };
        let initial = match sfx.shared_tempo_state() {
            SharedTempo::Agreed(bpm) => bpm.to_string(),
            SharedTempo::Mixed | SharedTempo::Invalid => String::new(),
        };
        self.close_sfx_typing_group();
        self.dialog = Some(Dialog::text("SFX tempo", &initial, TextAction::SfxTempo));
        self.status.clear();
    }

    /// Commit the tempo prompt value; `false` keeps the dialog open with an
    /// inline error.
    pub(crate) fn commit_sfx_tempo(&mut self, value: &str) -> bool {
        let trimmed = value.trim();
        let Some(bpm) = trimmed
            .parse::<u32>()
            .ok()
            .filter(|bpm| *bpm >= 1 && trimmed.chars().all(|c| c.is_ascii_digit()))
        else {
            self.set_status("tempo must be an integer of at least 1 BPM");
            return false;
        };
        let result = match self.sfx.as_mut() {
            Some(sfx) => sfx.set_shared_tempo(bpm),
            None => {
                self.set_status("no SFX is active");
                return false;
            }
        };
        match result {
            Ok(changed) => {
                if changed {
                    self.stop_sfx_playback_for_edit();
                    self.sync_text_cursor();
                    self.clamp_sfx_grid_view();
                }
                self.set_status(format!("BPM {bpm}"));
                true
            }
            Err(error) => {
                self.set_status(error.message());
                false
            }
        }
    }
}
