//! Application state: injected audio, the open song, page caches and the strip.
//!
//! Dispatch lives in [`super::input`], document actions in [`super::document`] and the
//! event loop in [`super::session`]. `main` only wires the terminal; state is injected: an
//! `Audio` handle (a recording fake in tests) and a working directory holding the songs,
//! templates and `.bgmrat-settings`, so no test changes the process directory or opens a
//! device.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::Instant;

use ratatui::Frame;
use ratatui::layout::Rect;

use crate::audio::{Audio, StepPosition};
use crate::model::defaults::builtin_library;
use crate::model::ids::{InstrumentId, PatternId, ToneId};
use crate::model::library::Library;
use crate::model::settings::INPUT_OCTAVE_MAX;
use crate::model::song::Song;
use crate::model::step::Lane;
use crate::storage::{SETTINGS_FILE_NAME, SettingsStore};

use super::configs::{self, ConfigRow};
use super::derived::DerivedCache;
use super::dialog::Dialog;
use super::export::{self, Summary};
use super::generator::GeneratorState;
use super::mouse::{MouseAction, MouseRegistry};
use super::regeneration::{RegenerationState, RetainedRegeneration};
use super::screen::{Screen, Tab};
use super::shell::{self, ShellLayout};
use super::songs::{self, SongRow};
use super::status::{self, StatusLine};
use super::strip::{self, MarkerCells, StepView};
use super::tracker::TrackerState;

/// Whether the event loop keeps running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Continue,
    Quit,
}

/// What owns the content area and content input right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActiveOverlay {
    Help,
    Regeneration,
    Tracker,
    Generator,
    Page(Tab),
}

/// The whole application.
pub struct App {
    pub(crate) dir: PathBuf,
    pub(crate) settings: SettingsStore,
    pub(crate) audio: Box<dyn Audio>,
    /// The compiled-in library, used when no song is open.
    pub(crate) builtin: Library,
    pub(crate) input_octave: u8,
    pub(crate) tab: Tab,
    pub(crate) help_open: bool,
    /// The current help page index; the renderer clamps it to the page count.
    pub(crate) help_page: usize,
    /// The page count the renderer last computed; one before the first draw.
    pub(crate) help_page_count: usize,
    pub(crate) song: Option<Song>,
    /// Monotonic revision of the open song document; runtime state only.
    pub(crate) document_revision: u64,
    /// App-owned derived facts keyed by [`Self::document_revision`].
    pub(crate) derived: DerivedCache,
    pub(crate) filename: Option<String>,
    pub(crate) dirty: bool,
    pub(crate) songs: Vec<SongRow>,
    pub(crate) templates: Vec<ConfigRow>,
    pub(crate) song_selection: usize,
    pub(crate) template_selection: usize,
    pub(crate) song_scroll: usize,
    pub(crate) template_scroll: usize,
    pub(crate) markers: MarkerCells,
    pub(crate) held_key: Option<u8>,
    /// The last note a strip click auditioned; the tone editor's re-audition reads it.
    pub(crate) last_strip_note: Option<u8>,
    pub(crate) status: StatusLine,
    pub(crate) mouse: MouseRegistry,
    pub(crate) dialog: Option<Dialog>,
    pub(crate) export_status: Option<String>,
    /// The last computed export summary; `None` means it must be rebuilt.
    pub(crate) export_summary: Option<Summary>,
    pub(crate) quit: bool,
    /// The playback step view the strip consumes.
    pub(crate) step_view: Option<StepView>,
    /// The tracker cursor's echo source.
    pub(crate) cursor: Option<(Lane, Option<u8>)>,
    pub(crate) selected_tone: Option<ToneId>,
    pub(crate) selected_instrument: Option<InstrumentId>,
    pub(crate) tracker_lane_tone: Option<ToneId>,
    pub(crate) pool_selection: Option<PatternId>,
    /// The open tracker overlay, if any.
    pub(crate) tracker: Option<TrackerState>,
    /// Clipboard shared by tracker copies and pastes.
    pub(crate) tracker_clipboard: Option<super::tracker::Clipboard>,
    /// Which Song pane has focus.
    pub(crate) song_focus: super::song::SongPane,
    pub(crate) arrangement_selection: usize,
    pub(crate) song_pool_scroll: usize,
    pub(crate) song_arrangement_scroll: usize,
    /// Whether the read-only pattern provenance popup is open.
    pub(crate) song_info: bool,
    /// Whether the read-only Warnings popup is open.
    pub(crate) warnings_open: bool,
    /// The latest generation result's warnings, retained across ordinary
    /// edits until the next warning-bearing generation/regeneration or a
    /// song replacement/undo/redo replaces or clears them. `None` means no
    /// warning-bearing generation has run since the last clear.
    pub(crate) latest_generation_warnings: Option<Vec<String>>,
    /// The open generator overlay, if any.
    pub(crate) generator: Option<GeneratorState>,
    /// The open Regeneration overlay, if any.
    pub(crate) regeneration: Option<RegenerationState>,
    /// The Tracker's retained Regeneration form for its current pattern,
    /// stored when a Tracker-originated overlay closes and reused by `Ctrl+E`
    /// and the quick regenerate keys until that pattern or song changes.
    pub(crate) tracker_regeneration: Option<RetainedRegeneration>,
    /// Song-snapshot undo and redo stacks.
    pub(crate) undo: VecDeque<Song>,
    pub(crate) redo: Vec<Song>,
    /// What the transport is currently playing.
    pub(crate) playing: super::playback::PlaybackKind,
    /// The play-range drag in progress; a tie drag resolves to `Start`/`End` by the
    /// first drag direction after the click.
    pub(crate) play_drag: Option<super::song::PlayDrag>,
    /// The range strip's rectangle and slot count, rebuilt each Song-page frame.
    pub(crate) range_strip: Option<(Rect, usize)>,
    /// The Library tab's cursor, focus and shared name editor.
    pub(crate) library: super::library::LibraryState,
    /// The running Library pattern preview, if any.
    pub(crate) preview: Option<super::library::PreviewState>,
    /// The lazily started localhost HTTPS operation API (ticket 03). Holds
    /// the UI-side receiver of the server thread's job channel; nothing is
    /// bound until `start_api` runs.
    pub(crate) api: super::api::ApiServer,
    /// Chat tab state: transcript, history, live run buffers and focus.
    pub(crate) chat: super::chat::ChatState,
    /// The injected agent runner (ticket 11's real `omp` process, a
    /// scripted fake in tests); events drain on every loop iteration.
    pub(crate) chat_runner: Box<dyn super::chat::ChatRunner>,
}

impl App {
    /// Build the app over `directory` with an injected audio handle.
    ///
    /// Startup always opens a fresh unsaved song on the Song tab: no file is
    /// restored or associated, whatever was open in a previous run.
    pub fn new(audio: Box<dyn Audio>, directory: impl Into<PathBuf>) -> Self {
        let dir: PathBuf = directory.into();
        let settings = SettingsStore::new(dir.join(SETTINGS_FILE_NAME));
        let input_octave = settings.load().input_octave.clamp(0, INPUT_OCTAVE_MAX);
        let mut app = Self {
            dir,
            settings,
            audio,
            builtin: builtin_library().unwrap_or_default(),
            input_octave,
            tab: Tab::Song,
            help_open: false,
            help_page: 0,
            help_page_count: 1,
            song: None,
            document_revision: 0,
            derived: DerivedCache::new(),
            filename: None,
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
            song_focus: super::song::SongPane::Pool,
            arrangement_selection: 0,
            song_pool_scroll: 0,
            song_arrangement_scroll: 0,
            song_info: false,
            warnings_open: false,
            latest_generation_warnings: None,
            generator: None,
            regeneration: None,
            tracker_regeneration: None,
            undo: VecDeque::new(),
            redo: Vec::new(),
            playing: super::playback::PlaybackKind::Stopped,
            play_drag: None,
            range_strip: None,
            library: super::library::LibraryState::default(),
            preview: None,
            api: super::api::ApiServer::new(),
            chat: super::chat::ChatState::new(),
            chat_runner: Box::new(super::chat::omp::OmpRunner::new()),
        };
        songs::refresh(&mut app);
        configs::refresh(&mut app);
        app.new_song();
        app
    }

    /// The active tab.
    pub fn tab(&self) -> Tab {
        self.tab
    }

    /// Switch tabs, dropping the previous screen's audition note and any preview.
    pub(crate) fn set_tab(&mut self, tab: Tab) {
        if self.tab == tab {
            return;
        }
        if self.tab == Tab::Library {
            self.selected_tone = None;
            self.selected_instrument = None;
        }
        self.tab = tab;
        self.last_strip_note = None;
        super::library::stop_preview(self);
        if tab == Tab::Chat {
            // Chat activation focuses the input and lazily starts the API.
            super::chat::activate(self);
        }
    }

    /// The open document's filename, which the status line always shows.
    pub fn filename(&self) -> Option<&str> {
        self.filename.as_deref()
    }

    /// Whether the open song has unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// The open song.
    pub fn song(&self) -> Option<&Song> {
        self.song.as_ref()
    }

    /// The input octave index `0..=4`.
    pub fn input_octave(&self) -> u8 {
        self.input_octave
    }

    /// BPM, slot and step for the status line.
    pub fn transport_summary(&self) -> (String, usize, usize) {
        let position: Option<StepPosition> = self.audio.position();
        (
            self.effective_bpm(),
            position.map_or(0, |position| position.slot),
            position.map_or(0, |position| position.step),
        )
    }

    /// The audio state shown on the status line.
    pub fn audio_state(&self) -> crate::audio::AudioState {
        self.audio.state()
    }

    /// The visible transient message.
    pub fn status_message(&self) -> Option<&str> {
        self.status.visible(Instant::now())
    }

    /// The full status line text.
    pub fn status_text(&self) -> String {
        status::line(self)
    }

    /// Show a transient status message.
    pub fn set_status(&mut self, message: impl Into<String>) {
        self.status.set_at(message, Instant::now());
    }

    /// Clear the transient message; every mutating edit calls this.
    pub fn mark_edited(&mut self) {
        self.status.clear();
        self.dirty = true;
        self.export_summary = None;
        self.bump_document_revision();
    }

    /// The open document's monotonic revision; runtime process state only.
    pub(crate) fn document_revision(&self) -> u64 {
        self.document_revision
    }

    /// Advance the document revision after a committed song change.
    /// Over-bumping a harmless non-change is acceptable; missing a bump is a
    /// defect.
    pub(crate) fn bump_document_revision(&mut self) {
        self.document_revision = self.document_revision.saturating_add(1);
    }

    /// The app-owned derived cache for the current document revision.
    pub(crate) fn derived(&self) -> &DerivedCache {
        &self.derived
    }

    /// The export summary, recompiled only when the song changed.
    pub(crate) fn export_summary(&mut self) -> Summary {
        if self.export_summary.is_none() {
            self.export_summary = Some(export::summary(self.song.as_ref()));
        }
        self.export_summary
            .clone()
            .expect("summary was just computed")
    }

    /// The overlay or tab owning the content area and content input.
    ///
    /// Precedence: help, regeneration, tracker, generator, then the active
    /// tab. Storage stays layered — a tracker can remain live under an open
    /// regeneration overlay.
    pub(crate) fn active_overlay(&self) -> ActiveOverlay {
        if self.help_open {
            ActiveOverlay::Help
        } else if self.regeneration.is_some() {
            ActiveOverlay::Regeneration
        } else if self.tracker.is_some() {
            ActiveOverlay::Tracker
        } else if self.generator.is_some() {
            ActiveOverlay::Generator
        } else {
            ActiveOverlay::Page(self.tab)
        }
    }

    /// The screen the shell renders: help, then the overlays, then the active tab.
    pub fn current_screen(&self) -> Screen {
        match self.active_overlay() {
            ActiveOverlay::Help => Screen::Help,
            ActiveOverlay::Regeneration => Screen::Regeneration,
            ActiveOverlay::Tracker => Screen::Tracker,
            ActiveOverlay::Generator => Screen::Generator,
            ActiveOverlay::Page(tab) => tab.screen(),
        }
    }

    /// Whether the event loop should keep redrawing.
    pub fn animating(&self) -> bool {
        self.audio.position().is_some()
            || self.status.visible(Instant::now()).is_some()
            || self.chat.run.is_running()
    }

    /// Whether a quit was accepted.
    pub fn should_quit(&self) -> bool {
        self.quit
    }

    /// Expire the transient message; the event loop calls this between inputs.
    /// Also drains queued API jobs so replies are never starved between
    /// inputs (the loop drains again before/after event handling).
    pub fn tick(&mut self) {
        self.status.tick(Instant::now());
        self.drain_api_requests();
        self.drain_chat_events();
    }

    /// The library audition resolves ids from: the open song's, else the built-ins.
    pub fn library(&self) -> &Library {
        self.song
            .as_ref()
            .map_or(&self.builtin, |song| &song.libraries)
    }

    /// Draw one frame: chrome, content, the one strip, hints and any dialog.
    pub fn draw(&mut self, frame: &mut Frame) {
        let shell = ShellLayout::new(frame.area());
        self.mouse.clear();
        self.drain_chat_events();
        self.refresh_playback_view();

        shell::draw_status(frame, self, shell.status);
        shell::draw_tabs(frame, self, shell.tabs);
        for (tab, rect) in shell::tab_rects(shell.tabs) {
            self.mouse.push(rect, MouseAction::Tab(tab));
        }

        let strip_layout = self.build_strip(shell);
        self.current_screen().draw(self, frame, shell.content);

        let white_row =
            shell
                .white_row
                .unwrap_or(Rect::new(shell.area.x, shell.area.y, shell.area.width, 1));
        let sharp_row =
            shell
                .sharp_row
                .unwrap_or(Rect::new(shell.area.x, shell.area.y, shell.area.width, 1));
        strip::draw(
            frame,
            &strip_layout,
            shell.bar_row,
            sharp_row,
            white_row,
            shell.shows_drum_abbreviations(),
            self.held_key,
        );
        self.register_strip_mouse(&strip_layout, shell);
        if let Some(hints) = shell.hints {
            shell::draw_hints(frame, hints);
        }
        if let Some(dialog) = &self.dialog {
            dialog.draw(frame, shell.content);
        }
    }
}

mod build;

#[cfg(test)]
mod tests;
