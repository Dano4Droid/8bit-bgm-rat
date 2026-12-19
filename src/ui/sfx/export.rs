//! SFX MML asset export action: validate every voice, refuse silent
//! documents before any name prompt, ask untitled SFX to save first, then
//! write per-voice `.mml` files and report the written paths.

use super::super::app::App;
use super::super::dialog::Intent;

impl App {
    /// Ctrl+E: export the active SFX's non-empty voices to
    /// `export/sfx/<name>/voice-<index>.mml`.
    pub(crate) fn export_sfx_action(&mut self) {
        let preflight = match self.sfx.as_ref() {
            Some(sfx) => sfx.export_preflight(),
            None => return,
        };
        if let Err(error) = preflight {
            self.set_status(error.message());
            return;
        }
        if self
            .sfx
            .as_ref()
            .is_some_and(|sfx| sfx.filename().is_none())
        {
            self.prompt_sfx_save_as(Some(Intent::ExportSfx));
            return;
        }
        let result = match self.sfx.as_ref() {
            Some(sfx) => sfx.export(),
            None => return,
        };
        match result {
            Ok(export) => self.set_status(format!("Exported {}", export.paths.join(", "))),
            Err(error) => self.set_status(error.message()),
        }
    }
}
