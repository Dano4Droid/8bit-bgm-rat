//! Construction of the isolated app a batch transaction runs against.
//!
//! The transaction mirrors only the state document mutations may read from
//! the live app; view, history, API, chat and transport state stay inert. The
//! live song is copied by the caller, while the built-in library is shared by
//! handle so constructing a transaction never deep-clones it.

use std::collections::VecDeque;
use std::rc::Rc;

use crate::audio::{Audio, StepPosition};
use crate::model::ids::{InstrumentId, ToneId};
use crate::model::song::Song;
use crate::storage::{SETTINGS_FILE_NAME, SettingsStore};
use crate::tracker::CompiledSong;

use super::super::api::ApiServer;
use super::super::chat::ChatState;
use super::super::chat::omp::OmpRunner;
use super::super::derived::DerivedCache;
use super::super::library::LibraryState;
use super::super::mouse::MouseRegistry;
use super::super::playback::PlaybackKind;
use super::super::screen::Tab;
use super::super::sfx::SfxUiState;
use super::super::song::SongPane;
use super::super::status::StatusLine;
use super::super::strip::MarkerCells;
use super::App;

impl App {
    /// Build the isolated app the batch runs against over the live app and
    /// the transaction's own song copy. Every field a document mutation may
    /// read is mirrored; everything else starts inert.
    pub(crate) fn transaction(live: &App, song: Song) -> Self {
        Self {
            dir: live.dir.clone(),
            settings: SettingsStore::new(live.dir.join(SETTINGS_FILE_NAME)),
            audio: Box::new(BatchAudio {
                position: live.audio.position(),
            }),
            builtin: Rc::clone(&live.builtin),
            input_octave: live.input_octave,
            tab: Tab::Song,
            help_open: false,
            help_page: 0,
            help_page_count: 1,
            song: Some(song),
            document_revision: 0,
            derived: DerivedCache::new(),
            filename: live.filename.clone(),
            dirty: false,
            songs: Vec::new(),
            templates: Vec::new(),
            song_selection: 0,
            template_selection: 0,
            song_scroll: 0,
            template_scroll: 0,
            markers: MarkerCells::default(),
            held_key: None,
            last_strip_note: None,
            status: StatusLine::default(),
            mouse: MouseRegistry::default(),
            dialog: None,
            export_status: None,
            export_summary: None,
            quit: false,
            step_view: None,
            cursor: None,
            selected_tone: None,
            selected_instrument: None,
            tracker_lane_tone: None,
            pool_selection: None,
            tracker: None,
            tracker_clipboard: None,
            song_focus: SongPane::Pool,
            arrangement_selection: 0,
            song_pool_scroll: 0,
            song_arrangement_scroll: 0,
            song_info: false,
            warnings_open: false,
            latest_generation_warnings: None,
            // Preset creation reads the live open form; a batch creates
            // exactly the preset a standalone call would.
            generator: live.generator.clone(),
            regeneration: None,
            tracker_regeneration: None,
            undo: VecDeque::new(),
            redo: Vec::new(),
            playing: PlaybackKind::Stopped,
            play_drag: None,
            range_strip: None,
            library: LibraryState::default(),
            preview: None,
            api: ApiServer::new(),
            chat: ChatState::new(),
            chat_runner: Box::new(OmpRunner::new()),
            sfx: None,
            sfx_ui: SfxUiState::fresh(),
        }
    }
}

/// No-op audio that mirrors only the live transport's playing/position state
/// for operation guards and swallows every playback mutation.
struct BatchAudio {
    position: Option<StepPosition>,
}

impl Audio for BatchAudio {
    fn preview_note(&mut self, _note: u8, _tone: ToneId) {}

    fn preview_instrument(&mut self, _note: u8, _instrument: InstrumentId, _tone: ToneId) {}

    fn play(
        &mut self,
        _compiled: &CompiledSong,
        _start_slot: usize,
        _end_slot: usize,
        _slice_start_tick: usize,
        _seek_tick: usize,
        _looped: bool,
    ) {
    }

    fn stop(&mut self) {}

    fn stop_preview(&mut self) {}

    fn position(&self) -> Option<StepPosition> {
        self.position
    }
}
