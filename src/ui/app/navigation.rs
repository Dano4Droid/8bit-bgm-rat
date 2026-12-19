//! Tab navigation and active-document accessors for [`super::App`].

use super::super::screen::Tab;
use super::App;

impl App {
    /// Switch tabs, dropping the previous screen's audition note and any preview.
    ///
    /// While an SFX is active every other tab is blocked with a visible
    /// message; entering the SFX tab from music first runs the music dirty
    /// guard and swaps the single active document.
    pub(crate) fn set_tab(&mut self, tab: Tab) {
        if self.sfx.is_some() {
            if tab != Tab::Sfx {
                self.set_status("Close SFX to return to music");
            }
            return;
        }
        if tab == Tab::Sfx {
            self.request_enter_sfx();
            return;
        }
        if self.tab == tab {
            return;
        }
        if self.tab == Tab::Library {
            self.selected_tone = None;
            self.selected_instrument = None;
        }
        self.tab = tab;
        self.last_strip_note = None;
        super::super::library::stop_preview(self);
        if tab == Tab::Chat {
            // Chat activation focuses the input and lazily starts the API.
            super::super::chat::activate(self);
        }
    }

    /// The active document's filename, which the status line always shows.
    pub fn filename(&self) -> Option<&str> {
        match &self.sfx {
            Some(sfx) => sfx.filename(),
            None => self.filename.as_deref(),
        }
    }

    /// Whether the active song or SFX document has unsaved changes.
    pub fn is_dirty(&self) -> bool {
        match &self.sfx {
            Some(sfx) => sfx.is_dirty(),
            None => self.dirty,
        }
    }
}
