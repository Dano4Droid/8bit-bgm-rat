//! Mode transitions and document actions for the SFX tab.

use super::super::app::App;
use super::super::chat::ChatState;
use super::super::dialog::{Dialog, Intent, TextAction};
use super::super::playback::PlaybackKind;
use super::super::screen::Tab;
use super::{SfxPicker, SfxUiState};
use crate::sfx::SfxService;

impl App {
    /// Whether the active SFX document has unsaved edits.
    pub(crate) fn sfx_dirty(&self) -> bool {
        self.sfx.as_ref().is_some_and(SfxService::is_dirty)
    }

    /// Enter the SFX tab from music, guarding a dirty song first.
    pub(crate) fn request_enter_sfx(&mut self) {
        if self.sfx.is_some() {
            return;
        }
        if self.dirty {
            self.dialog = Some(Dialog::dirty(Intent::EnterSfx));
        } else {
            self.enter_sfx();
        }
    }

    /// Drop the song and all song-scoped runtime state, then open a new
    /// untitled SFX editor.
    pub(crate) fn enter_sfx(&mut self) {
        if self.sfx.is_some() {
            return;
        }
        self.drop_song_for_sfx();
        self.chat_runner.stop();
        self.chat = ChatState::new();
        self.sfx = Some(SfxService::new(self.dir.clone()));
        self.sfx_ui = SfxUiState::fresh();
        self.help_open = false;
        self.tab = Tab::Sfx;
        self.status.clear();
    }

    /// Stop any audio and clear song-owned view state shared by both mode
    /// transitions.
    fn stop_audio_and_clear_view(&mut self) {
        self.audio.stop();
        self.audio.stop_preview();
        self.playing = PlaybackKind::Stopped;
        self.step_view = None;
        self.play_drag = None;
        self.range_strip = None;
        self.markers.clear();
        self.held_key = None;
        self.last_strip_note = None;
        self.cursor = None;
    }

    /// Drop the open song and every song-scoped cache, selection, overlay,
    /// undo stack, chat binding/runner state and pending music transport.
    fn drop_song_for_sfx(&mut self) {
        self.stop_audio_and_clear_view();
        self.song = None;
        self.filename = None;
        self.dirty = false;
        self.bump_document_revision();
        self.derived = super::super::derived::DerivedCache::new();
        self.undo.clear();
        self.redo.clear();
        self.export_summary = None;
        self.export_status = None;
        self.reset_after_song_replaced();
        self.tracker_lane_tone = None;
        self.song_pool_scroll = 0;
        self.song_arrangement_scroll = 0;
    }

    /// Close the SFX after its dirty guard, dropping it and returning to
    /// startup-style music state: a fresh unsaved song on the Song tab.
    pub(crate) fn close_sfx_to_music(&mut self) {
        if self.sfx.is_none() {
            return;
        }
        if let Some(mut service) = self.sfx.take() {
            service.close();
        }
        self.sfx_ui = SfxUiState::fresh();
        self.stop_audio_and_clear_view();
        self.chat_runner.stop();
        self.derived = super::super::derived::DerivedCache::new();
        self.song_selection = 0;
        self.template_selection = 0;
        self.song_scroll = 0;
        self.template_scroll = 0;
        self.songs.clear();
        self.templates.clear();
        super::super::songs::refresh(self);
        super::super::configs::refresh(self);
        self.new_song();
        self.chat = ChatState::new();
        self.tab = Tab::Song;
        self.status.clear();
    }

    /// Close SFX, guarding a dirty document with Save / Discard / Cancel.
    pub(crate) fn request_close_sfx(&mut self) {
        if self.sfx.is_none() {
            return;
        }
        if self.sfx_dirty() {
            self.dialog = Some(Dialog::dirty(Intent::CloseSfx));
        } else {
            self.close_sfx_to_music();
        }
    }

    /// New SFX, guarding a dirty active SFX.
    pub(crate) fn request_new_sfx(&mut self) {
        if self.sfx.is_none() {
            return;
        }
        if self.sfx_dirty() {
            self.dialog = Some(Dialog::dirty(Intent::NewSfx));
        } else {
            self.new_sfx();
        }
    }

    /// Replace the active SFX with a new untitled clean one-voice document,
    /// resetting loop/entry placeholders and picker state.
    pub(crate) fn new_sfx(&mut self) {
        if let Some(sfx) = self.sfx.as_mut() {
            sfx.new_document();
            self.sfx_ui.reset_document();
            self.status.clear();
        }
    }

    /// Open the saved-SFX picker overlay (browsing never guards).
    pub(crate) fn open_sfx_picker(&mut self) {
        let Some(sfx) = self.sfx.as_ref() else {
            return;
        };
        match sfx.list() {
            Ok(entries) => {
                self.sfx_ui.picker = Some(SfxPicker::new(entries));
                self.status.clear();
            }
            Err(error) => self.set_status(error.message()),
        }
    }

    /// Load the saved SFX `name` into the active service. Failure leaves the
    /// current document, binding, dirty flag and picker untouched.
    pub(crate) fn open_sfx_name(&mut self, name: &str) -> bool {
        let Some(sfx) = self.sfx.as_mut() else {
            return false;
        };
        match sfx.open_into(name) {
            Ok(()) => {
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

    /// Save the active SFX to its bound name, or prompt Save As when untitled.
    pub(crate) fn save_sfx_action(&mut self, after: Option<Intent>) {
        let Some(name) = self
            .sfx
            .as_ref()
            .and_then(|sfx| sfx.filename().map(str::to_owned))
        else {
            self.prompt_sfx_save_as(after);
            return;
        };
        self.save_sfx_to(&name, after);
    }

    /// Save under `name` through the confirmed-caller seam (Save / dirty guard
    /// Save); validates every voice and leaves state untouched on failure.
    pub(crate) fn save_sfx_to(&mut self, name: &str, after: Option<Intent>) -> bool {
        let Some(sfx) = self.sfx.as_mut() else {
            return false;
        };
        match sfx.save_as(name, true) {
            Ok(()) => {
                self.finish_sfx_save(after);
                true
            }
            Err(error) => {
                self.set_status(error.message());
                false
            }
        }
    }

    /// Open the Save SFX As text prompt, preloaded with the bound name.
    pub(crate) fn prompt_sfx_save_as(&mut self, after: Option<Intent>) {
        let initial = self
            .sfx
            .as_ref()
            .and_then(|sfx| sfx.filename().map(str::to_owned))
            .unwrap_or_default();
        self.dialog = Some(Dialog::text(
            "Save SFX as",
            &initial,
            TextAction::SaveSfxAs { after },
        ));
    }

    /// The UI follow-up after a successful SFX save.
    pub(crate) fn finish_sfx_save(&mut self, after: Option<Intent>) {
        self.set_status("Saved");
        if let Some(intent) = after {
            self.proceed(intent);
        }
    }
}
