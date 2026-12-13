//! Application state: injected audio, the open song, page caches and the strip.
//!
//! Dispatch lives in [`super::input`], document actions in [`super::document`] and the
//! event loop in [`super::session`]. `main` only wires the terminal; state is injected: an
//! `Audio` handle (a recording fake in tests) and a working directory holding the songs,
//! templates and `.bgmrat-settings`, so no test changes the process directory or opens a
//! device.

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
use super::dialog::Dialog;
use super::export::{self, Summary};
use super::generator::GeneratorState;
use super::mouse::{MouseAction, MouseRegistry};
use super::screen::{Screen, Tab};
use super::shell::{self, ShellLayout};
use super::songs::{self, SongRow};
use super::status::{self, StatusLine};
use super::strip::{self, MarkerCells, StepView, StripInput, StripLayout};
use super::tracker::TrackerState;

/// Whether the event loop keeps running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Continue,
    Quit,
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
    pub(crate) song: Option<Song>,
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
    /// The open generator overlay, if any.
    pub(crate) generator: Option<GeneratorState>,
    /// Song-snapshot undo and redo stacks.
    pub(crate) undo: Vec<Song>,
    pub(crate) redo: Vec<Song>,
    /// What the transport is currently playing.
    pub(crate) playing: super::playback::PlaybackKind,
    /// The play-range handle being dragged.
    pub(crate) play_drag: Option<super::song::RangeHandle>,
    /// The range strip's rectangle and slot count, rebuilt each Song-page frame.
    pub(crate) range_strip: Option<(Rect, usize)>,
}

impl App {
    /// Build the app over `directory` with an injected audio handle.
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
            tab: Tab::Songs,
            help_open: false,
            song: None,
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
            generator: None,
            undo: Vec::new(),
            redo: Vec::new(),
            playing: super::playback::PlaybackKind::Stopped,
            play_drag: None,
            range_strip: None,
        };
        songs::refresh(&mut app);
        configs::refresh(&mut app);
        app
    }

    /// The active tab.
    pub fn tab(&self) -> Tab {
        self.tab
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
    #[allow(dead_code)] // read by the page tests and later tickets
    pub fn song(&self) -> Option<&Song> {
        self.song.as_ref()
    }

    /// The input octave index `0..=4`.
    #[allow(dead_code)] // read by the shell test and ticket 08's entry
    pub fn input_octave(&self) -> u8 {
        self.input_octave
    }

    /// BPM, slot and step for the status line.
    pub fn transport_summary(&self) -> (String, usize, usize) {
        let bpm = self.song.as_ref().map_or_else(
            || "-".to_owned(),
            |song| (28800 / song.generator.speed.max(1)).to_string(),
        );
        let position: Option<StepPosition> = self.audio.position();
        (
            bpm,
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

    /// The screen the shell renders: help, then the overlays, then the active tab.
    pub fn current_screen(&self) -> Screen {
        if self.help_open {
            Screen::Help
        } else if self.tracker.is_some() {
            Screen::Tracker
        } else if self.generator.is_some() {
            Screen::Generator
        } else {
            self.tab.screen()
        }
    }

    /// Whether the event loop should keep redrawing.
    pub fn animating(&self) -> bool {
        self.audio.position().is_some() || self.status.visible(Instant::now()).is_some()
    }

    /// Whether a quit was accepted.
    #[allow(dead_code)] // the event loop returns directly; tests ask
    pub fn should_quit(&self) -> bool {
        self.quit
    }

    /// Expire the transient message; the event loop calls this between inputs.
    pub fn tick(&mut self) {
        self.status.tick(Instant::now());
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

    fn build_strip(&mut self, shell: ShellLayout) -> StripLayout {
        let filename = self.filename.clone().unwrap_or_default();
        let song_name = match self.song.as_ref() {
            Some(song) if !song.metadata.title.is_empty() => song.metadata.title.clone(),
            _ => filename,
        };
        let melody_low = self
            .song
            .as_ref()
            .map(|song| song.generator.melo_lowest_note);
        let preset_low = if self.song.is_none() {
            self.builtin
                .presets
                .first()
                .map(|preset| preset.melo_lowest_note)
        } else {
            None
        };
        let instruments: &[crate::model::instrument::Instrument] = match &self.song {
            Some(song) => song.libraries.instruments.as_slice(),
            None => self.builtin.instruments.as_slice(),
        };
        let cursor = self.cursor_note();
        let input = StripInput {
            area: shell.area,
            input_octave: self.input_octave,
            song_name: &song_name,
            melody_low,
            preset_low,
            instruments,
            step: self.step_view.as_ref(),
            cursor,
        };
        strip::layout(input, &mut self.markers)
    }

    /// The tracker cursor's pitched note for the strip echo, if it sits on one.
    fn cursor_note(&self) -> Option<(Lane, Option<u8>)> {
        let tracker = self.tracker.as_ref()?;
        let song = self.song.as_ref()?;
        let pattern = song.pattern(tracker.pattern_id)?;
        let lane = tracker.cursor_lane()?;
        let step = pattern.steps.get(tracker.cursor_step)?;
        let note = step.lane(lane).note.pitch();
        Some((lane, note))
    }

    fn register_strip_mouse(&mut self, strip_layout: &StripLayout, shell: ShellLayout) {
        let bar_y = shell.bar_row.map(|row| row.y);
        let sharp_y = shell.sharp_row.map(|row| row.y);
        let white_y = shell.white_row.map(|row| row.y);
        for y in [bar_y, sharp_y, white_y].into_iter().flatten() {
            self.mouse.push(
                Rect::new(shell.area.x, y, strip::ARROW_CELLS, 1),
                MouseAction::OctaveDown,
            );
            self.mouse.push(
                Rect::new(
                    shell.area.x + strip::STRIP_WIDTH - strip::ARROW_CELLS,
                    y,
                    strip::ARROW_CELLS,
                    1,
                ),
                MouseAction::OctaveUp,
            );
        }
        // Keys register after the arrows; sharps after whites so the topmost wins.
        for sharp in [false, true] {
            let row = if sharp { sharp_y } else { white_y };
            let Some(y) = row else {
                continue;
            };
            for key in strip_layout.keys.iter().filter(|key| key.sharp == sharp) {
                self.mouse.push(
                    Rect::new(key.x, y, key.width, 1),
                    MouseAction::StripKey(key.note),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests;
