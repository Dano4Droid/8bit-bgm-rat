//! Document actions: open, new, save, save as, and the prompts that protect them.

use crate::model::song::{
    FORMAT_VERSION, Playback, SONG_FORMAT, Song, SongGenerator, SongMetadata,
};
use crate::model::template::Template;
use crate::storage::{
    load_song, load_template, save_song, save_template, song_path, template_path,
};

use super::app::App;
use super::dialog::{Dialog, Intent};
use super::screen::Tab;

impl App {
    /// Load the song named `name` from the working directory.
    pub(crate) fn open_song_name(&mut self, name: &str) {
        let path = song_path(&self.dir, name);
        match load_song(&path) {
            Ok(song) => {
                self.audio.set_library(&song.libraries);
                self.song = Some(song);
                self.filename = Some(name.to_owned());
                self.dirty = false;
                self.markers.clear();
                self.held_key = None;
                self.cursor = None;
                self.step_view = None;
                self.export_summary = None;
                self.undo.clear();
                self.redo.clear();
                self.tracker = None;
                self.tracker_clipboard = None;
                self.generator = None;
                self.playing = super::playback::PlaybackKind::Stopped;
                self.audio.stop();
                self.arrangement_selection = 0;
                self.song_focus = super::song::SongPane::Pool;
                self.pool_selection = None;
                self.song_info = false;
                self.library = super::library::LibraryState::default();
                self.preview = None;
                self.selected_tone = None;
                self.selected_instrument = None;
                self.set_tab(Tab::Song);
                self.set_status("Loaded");
            }
            Err(error) => self.set_status(error.to_string()),
        }
    }

    /// Open the selected Songs row, prompting first when the song is dirty.
    pub(crate) fn open_selected_song(&mut self) {
        let Some(row) = self.songs.get(self.song_selection) else {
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
    pub(crate) fn new_song(&mut self) {
        let preset = self.builtin.presets.first().cloned();
        let generator = SongGenerator {
            preset: Some(0),
            seed: rand::random::<u64>(),
            bars: 8,
            share_identical: true,
            speed: preset.as_ref().map_or(216, |preset| preset.speed),
            meter: crate::model::step::Meter::COMMON,
            step: 16,
            chord: preset.as_ref().map_or(0, |preset| preset.chord),
            bass: preset.as_ref().map_or(0, |preset| preset.bass),
            bass_quantize: preset.as_ref().map_or(14, |preset| preset.bass_quantize),
            bass_final_bar: 8,
            drums: preset.as_ref().map_or(0, |preset| preset.drums),
            drums_final_bar: 4,
            melo_tone: preset.as_ref().map_or(0, |preset| preset.melo_tone),
            sub_tone: preset.as_ref().map_or(0, |preset| preset.sub_tone),
            melo_lowest_note: preset.as_ref().map_or(28, |preset| preset.melo_lowest_note),
            melo_density: preset.as_ref().map_or(2, |preset| preset.melo_density),
            melo_use16: preset.as_ref().is_none_or(|preset| preset.melo_use16),
            transpose: 0,
            layout: preset
                .as_ref()
                .map_or(crate::model::layout::Layout::SUB_DRUMS, |preset| {
                    preset.layout
                }),
        };
        let song = Song {
            format: SONG_FORMAT.to_owned(),
            version: FORMAT_VERSION,
            libraries: self.builtin.clone(),
            metadata: SongMetadata::default(),
            generator,
            patterns: Vec::new(),
            arrangement: Vec::new(),
            playback: Playback {
                looping: true,
                play_start: 0,
                play_end: 0,
            },
        };
        self.audio.set_library(&song.libraries);
        self.song = Some(song);
        self.filename = None;
        self.dirty = false;
        self.markers.clear();
        self.held_key = None;
        self.cursor = None;
        self.step_view = None;
        self.export_summary = None;
        self.undo.clear();
        self.redo.clear();
        self.tracker = None;
        self.tracker_clipboard = None;
        self.generator = None;
        self.playing = super::playback::PlaybackKind::Stopped;
        self.audio.stop();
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
        if self.dirty {
            self.dialog = Some(Dialog::dirty(Intent::Quit));
        } else {
            self.quit = true;
        }
    }

    /// New, prompting first when the song is dirty.
    pub(crate) fn request_new(&mut self) {
        if self.dirty {
            self.dialog = Some(Dialog::dirty(Intent::New));
        } else {
            self.new_song();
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
        self.dialog = Some(Dialog::text(
            "Save song as",
            &initial,
            super::dialog::TextAction::SaveAs { after },
        ));
    }

    pub(crate) fn save_to(&mut self, name: &str, after: Option<Intent>) -> bool {
        let Some(song) = self.song.as_ref() else {
            self.set_status("no song open");
            return false;
        };
        let path = song_path(&self.dir, name);
        match save_song(&path, song) {
            Ok(()) => {
                self.filename = Some(name.to_owned());
                self.dirty = false;
                self.set_status("Saved");
                if let Some(intent) = after {
                    self.proceed(intent);
                }
                true
            }
            Err(error) => {
                self.set_status(error.to_string());
                false
            }
        }
    }

    pub(crate) fn proceed(&mut self, intent: Intent) {
        match intent {
            Intent::Quit => self.quit = true,
            Intent::New => self.new_song(),
            Intent::Open(name) => self.open_song_name(&name),
        }
    }

    pub(crate) fn prompt_rename_song(&mut self) {
        let Some(row) = self.songs.get(self.song_selection) else {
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
        let Some(row) = self.songs.get(self.song_selection) else {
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
    pub(crate) fn save_template_from_song(&mut self) {
        let Some(song) = self.song.as_ref() else {
            self.set_status("open a song to save its library");
            return;
        };
        let Some(row) = self.templates.get(self.template_selection).cloned() else {
            self.set_status("select a template to write");
            return;
        };
        let template = Template::new(song.libraries.clone());
        let path = template_path(&self.dir, &row.name);
        match save_template(&path, &template) {
            Ok(()) => {
                let name = row.name.clone();
                super::configs::refresh(self);
                self.set_status(format!("Saved template {name}"));
            }
            Err(error) => self.set_status(error.to_string()),
        }
    }

    /// Apply the selected template's library to the open song after validating every
    /// reference; one undo step restores the previous library.
    pub(crate) fn apply_template_to_song(&mut self) {
        let Some(song) = self.song.as_ref() else {
            self.set_status("open a song to apply a template");
            return;
        };
        let Some(row) = self.templates.get(self.template_selection).cloned() else {
            self.set_status("select a template to apply");
            return;
        };
        let path = template_path(&self.dir, &row.name);
        let template = match load_template(&path) {
            Ok(template) => template,
            Err(error) => {
                self.set_status(error.to_string());
                return;
            }
        };
        if super::library::replacement_edits_progressions(self, &template.libraries.chords) {
            self.set_status(super::library::LOCKED_MESSAGE);
            return;
        }
        if let Err(message) =
            super::library::references::apply_compatible(song, &template.libraries)
        {
            self.set_status(message);
            return;
        }
        super::library::stop_preview(self);
        self.push_undo();
        if let Some(song) = self.song.as_mut() {
            song.libraries = template.libraries;
        }
        let library = self.library().clone();
        self.audio.set_library(&library);
        self.mark_edited();
        self.set_status("Applied template");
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
