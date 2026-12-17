//! `apply_ops`: run an ordered list of document-mutation operations as one
//! atomic unit.
//!
//! Entries are parsed and class-checked by the API parser before this module
//! runs. Here they execute in order through the shared dispatch against an
//! isolated transaction copy of the app — clone of the live song, same
//! built-in library, workspace and filename, but inert view/playback state and
//! a no-op audio stub that only mirrors whether the live transport is
//! playing (so `transpose_step_range`'s guard sees the live transport). Inner
//! snapshots, dirty marks and summaries stay on the transaction. On success a
//! final song differing from the pre-batch clone commits as one snapshot and
//! one dirty mark, followed by one consolidated sync of every live side
//! effect the transaction suppressed. Any inner failure discards the
//! transaction untouched.

use crate::audio::{Audio, StepPosition};
use crate::model::ids::{InstrumentId, ToneId};
use crate::model::song::Song;
use crate::storage::{SETTINGS_FILE_NAME, SettingsStore};
use crate::tracker::CompiledSong;

use super::super::api::ApiServer;
use super::super::app::App;
use super::super::chat::ChatState;
use super::super::chat::omp::OmpRunner;
use super::super::library::LibraryState;
use super::super::mouse::MouseRegistry;
use super::super::playback::PlaybackKind;
use super::super::screen::Tab;
use super::super::song::SongPane;
use super::super::status::StatusLine;
use super::super::strip::MarkerCells;
use super::execute::execute_inner;
use super::outputs::OperationOutput;
use super::outputs_app::AppOutput;
use super::requests::OperationRequest;
use super::support::open_song;
use super::types::OperationError;

/// Execute a parsed batch. The open-song guard runs first: without a pre-batch
/// song there is nothing to clone, run against, or roll back to.
pub(crate) fn apply_ops(
    app: &mut App,
    ops: Vec<OperationRequest>,
) -> Result<OperationOutput, OperationError> {
    let baseline = open_song(app)?.clone();
    let mut transaction = transaction_app(app, baseline.clone());
    let mut results = Vec::with_capacity(ops.len());
    for (index, request) in ops.into_iter().enumerate() {
        let name = request.name();
        match execute_inner(&mut transaction, request) {
            Ok(output) => results.push(output),
            Err(error) => return Err(error.for_batch_entry(index, name)),
        }
    }
    let changed = transaction
        .song
        .as_ref()
        .is_some_and(|song| *song != baseline);
    if changed {
        commit(
            app,
            transaction.song.take().expect("transaction keeps its song"),
            &results,
        );
    }
    Ok(OperationOutput::OperationsApplied { results })
}

/// Install the transaction's song as one undoable unit and replay its live
/// view/playback follow-ups.
fn commit(app: &mut App, song: Song, results: &[OperationOutput]) {
    // The live song is still byte-identical to the snapshot `push_undo` takes.
    app.push_undo();
    app.song = Some(song);
    app.mark_edited();
    let (libraries, looping) = {
        let song = app.song.as_ref().expect("the committed song is installed");
        (song.libraries.clone(), song.playback.looping)
    };
    app.audio.set_library(&libraries);
    app.audio.set_looped(looping);
    replay_follow_ups(app, results);
}

/// The batch-level replacement for every view/playback side effect the inner
/// operations performed on the transaction: per-output follow-ups in entry
/// order, then the batch-wide normalization.
fn replay_follow_ups(app: &mut App, results: &[OperationOutput]) {
    for output in results {
        match output {
            OperationOutput::PatternDeleted { pattern_id, .. } => {
                app.repair_after_pattern_deleted(*pattern_id);
            }
            OperationOutput::ArrangementSlotRemoved { .. } => {
                app.clamp_arrangement_selection();
            }
            OperationOutput::StepLaneNoteSet { .. }
            | OperationOutput::StepLaneCleared { .. }
            | OperationOutput::StepTimingCleared { .. }
            | OperationOutput::StepRangeDeleted { .. }
            | OperationOutput::StepRangeTransposed { .. }
            | OperationOutput::StepTimingUpdated { .. }
            | OperationOutput::LaneControlsUpdated { .. } => {
                if app.tracker.is_some() {
                    app.tracker_lane_tone = super::super::tracker::current_lane_tone(app);
                }
            }
            OperationOutput::PatternLayoutUpdated {
                pattern_id,
                changed: true,
                ..
            } => {
                if app
                    .tracker
                    .as_ref()
                    .is_some_and(|tracker| tracker.pattern_id == *pattern_id)
                {
                    super::super::tracker::refresh_lanes(app);
                }
            }
            OperationOutput::TransposeCommitted { changed: true, .. } => {
                if app.tracker.is_some() {
                    super::super::tracker::refresh_lanes(app);
                }
            }
            OperationOutput::App(AppOutput::TemplateApplied { .. }) => {
                super::super::library::stop_preview(app);
            }
            OperationOutput::LibraryItemDeleted { kind, .. } => {
                if app.library.page == kind.page() {
                    let page = app.library.page;
                    let len = page.len(app.library());
                    app.library.item = app.library.item.min(len.saturating_sub(1));
                }
            }
            _ => {}
        }
    }
    // A changed batch never leaves a transport playing over rewritten song
    // data, and its markers describe the pre-batch song.
    app.stop_playback_if_song_replaced();
    app.markers.clear();
    if app.tracker.is_some() {
        super::super::tracker::refresh_lanes(app);
    }
    repair_stale_selections(app);
    // Standalone generation resets the pool/arrangement cursors and both
    // Song-page scrolls; the transaction's copy of that effect is ours.
    if results
        .iter()
        .any(|output| matches!(output, OperationOutput::SongGenerated { .. }))
    {
        app.pool_selection = app
            .song
            .as_ref()
            .and_then(|song| song.patterns.first())
            .map(|pattern| pattern.id);
        app.arrangement_selection = 0;
        app.song_pool_scroll = 0;
        app.song_arrangement_scroll = 0;
    }
}

/// A dangling pool selection falls back to the first pattern and the
/// arrangement cursor clamps into the committed arrangement.
fn repair_stale_selections(app: &mut App) {
    let first = app
        .song
        .as_ref()
        .and_then(|song| song.patterns.first())
        .map(|pattern| pattern.id);
    let dangling = app.pool_selection.is_some_and(|id| {
        app.song
            .as_ref()
            .is_some_and(|song| song.pattern(id).is_none())
    });
    if dangling {
        app.pool_selection = first;
    }
    let len = app.song.as_ref().map_or(0, |song| song.arrangement.len());
    app.arrangement_selection = app.arrangement_selection.min(len.saturating_sub(1));
}

/// The isolated app the batch runs against. Everything a document mutation
/// reads is mirrored from the live app; everything it writes outside the song
/// is inert or confined to the transaction.
fn transaction_app(live: &App, song: Song) -> App {
    App {
        dir: live.dir.clone(),
        settings: SettingsStore::new(live.dir.join(SETTINGS_FILE_NAME)),
        audio: Box::new(BatchAudio {
            position: live.audio.position(),
        }),
        builtin: live.builtin.clone(),
        input_octave: live.input_octave,
        tab: Tab::Song,
        help_open: false,
        help_page: 0,
        help_page_count: 1,
        song: Some(song),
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
        // Preset creation reads the live open form; a batch creates exactly
        // the preset a standalone call would.
        generator: live.generator.clone(),
        undo: Vec::new(),
        redo: Vec::new(),
        playing: PlaybackKind::Stopped,
        play_drag: None,
        range_strip: None,
        library: LibraryState::default(),
        preview: None,
        api: ApiServer::new(),
        chat: ChatState::new(),
        chat_runner: Box::new(OmpRunner::new()),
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
