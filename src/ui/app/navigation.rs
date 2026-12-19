//! Tab navigation and active-document accessors for [`super::App`].

use super::super::screen::Tab;
use super::App;

impl App {
    /// Whether `tab` is functional with the active document.
    ///
    /// The single source of truth for tab dim styling, bracket cycling, tab
    /// clicks and tab switching. A song document enables every tab except SFX;
    /// an SFX document keeps only SFX and Files usable.
    pub(crate) fn tab_enabled(&self, tab: Tab) -> bool {
        match &self.sfx {
            None => tab != Tab::Sfx,
            Some(_) => {
                // Only SFX and Files stay usable while an SFX document is
                // active. The later Chat-in-SFX spec extends this enabled set
                // here; Chat stays disabled until then.
                matches!(tab, Tab::Sfx | Tab::Files)
            }
        }
    }

    /// Switch tabs, dropping the previous screen's audition note and any preview.
    ///
    /// Disabled tabs never switch: they only show status feedback. Switching
    /// never enters SFX or drops a document; SFX entry is a Files action.
    pub(crate) fn set_tab(&mut self, tab: Tab) {
        if !self.tab_enabled(tab) {
            if self.sfx.is_some() {
                self.set_status("Close SFX to return to music");
            } else {
                self.set_status("Open or create an SFX in Files");
            }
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
        if tab == Tab::Files {
            super::super::files::refresh(self);
        }
        if tab == Tab::Chat {
            // Chat activation enters Neutral focus (never auto-focuses the
            // input) and lazily starts the API.
            super::super::chat::activate(self);
        }
    }

    /// Move to the next/previous enabled tab, wrapping and skipping disabled
    /// tabs.
    pub(crate) fn cycle_tab(&mut self, forward: bool) {
        let mut candidate = if forward {
            self.tab.next()
        } else {
            self.tab.previous()
        };
        for _ in 0..Tab::ALL.len() {
            if self.tab_enabled(candidate) {
                self.set_tab(candidate);
                return;
            }
            candidate = if forward {
                candidate.next()
            } else {
                candidate.previous()
            };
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
