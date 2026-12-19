//! Mode transitions and document save actions for the SFX tab.

use super::super::app::App;
use super::super::chat::ChatState;
use super::super::dialog::{Dialog, Intent, TextAction};
use super::super::playback::PlaybackKind;
use super::super::screen::Tab;
use super::SfxUiState;
use crate::sfx::SfxService;

impl App {
    /// Whether the active SFX document has unsaved edits.
    pub(crate) fn sfx_dirty(&self) -> bool {
        self.sfx.as_ref().is_some_and(SfxService::is_dirty)
    }

    /// New SFX from the Files page: with a song active, guard the dirty song
    /// and open a fresh untitled SFX on the SFX tab; with an SFX active, run
    /// the dirty-SFX guard and replace it with a new untitled SFX.
    pub(crate) fn request_new_sfx_from_files(&mut self) {
        if self.sfx.is_some() {
            self.request_new_sfx();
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
        let service = SfxService::new(self.dir.clone());
        self.enter_sfx_with_service(service, None);
    }

    /// Drop the song and all song-scoped runtime state, then enter SFX mode
    /// with an already loaded (or freshly created) service.
    pub(crate) fn enter_sfx_with_service(&mut self, service: SfxService, status: Option<String>) {
        self.drop_song_for_sfx();
        self.chat_runner.stop();
        self.chat = ChatState::new();
        self.sfx = Some(service);
        self.sfx_ui = SfxUiState::fresh();
        self.sfx_ui.cursor = self
            .sfx
            .as_ref()
            .and_then(|sfx| sfx.voice(0))
            .map_or(0, |text| text.chars().count());
        self.help_open = false;
        self.tab = Tab::Sfx;
        self.status.clear();
        super::super::files::refresh(self);
        if let Some(message) = status {
            self.set_status(message);
        }
    }

    /// Drop the active SFX document and its view state when an opened song
    /// replaces it. The caller has already loaded and validated the song.
    pub(crate) fn drop_sfx_for_music(&mut self) {
        if let Some(mut service) = self.sfx.take() {
            service.close();
        }
        self.sfx_ui = SfxUiState::fresh();
        self.stop_audio_and_clear_view();
        self.chat_runner.stop();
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
        self.file_selection = 0;
        self.template_selection = 0;
        self.file_scroll = 0;
        self.template_scroll = 0;
        self.files.clear();
        self.templates.clear();
        super::super::files::refresh(self);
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
        self.stop_sfx_playback_for_edit();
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
        self.stop_sfx_playback_for_edit();
        if self.sfx_dirty() {
            self.dialog = Some(Dialog::dirty(Intent::NewSfx));
        } else {
            self.new_sfx();
        }
    }

    /// Replace the active SFX with a new untitled clean one-voice document,
    /// resetting loop/entry placeholders and picker state.
    pub(crate) fn new_sfx(&mut self) {
        if self.sfx.is_some() {
            self.stop_sfx_playback_for_edit();
        }
        if let Some(sfx) = self.sfx.as_mut() {
            sfx.new_document();
            self.sfx_ui.reset_document();
            self.tab = Tab::Sfx;
            self.status.clear();
            super::super::files::refresh(self);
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
        super::super::files::refresh(self);
        if let Some(intent) = after {
            self.proceed(intent);
        }
    }
}
