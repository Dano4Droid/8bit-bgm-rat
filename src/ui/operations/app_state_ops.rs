//! Playback transport, app-settings and open-song document-read operations.
//!
//! App-state family: starting/stopping playback and changing the input
//! octave take no undo snapshot, never mark the song dirty and emit no
//! summary. Song looping is the documented carve-out in this module: it is
//! a document field (`playback.looping`), so changing it marks dirty with
//! no undo snapshot and summarises — exactly the manual `l` key. UI-only
//! follow-ups (the Song page's pool-pane focus on song start, status text)
//! stay in the transport wrappers in `playback.rs`/`audition.rs`.

use crate::model::settings::{SETTINGS_VERSION, Settings};
use crate::model::song::PATTERN_STEPS;
use crate::tracker::compile::compile;

use super::super::app::App;
use super::super::playback::PlaybackKind;
use super::outputs::OperationOutput;
use super::outputs_app::AppOutput;
use super::support::{open_song, open_song_mut, validation_failed};
use super::types::OperationError;

/// Start (or restart) song playback from the play range. The caller is the
/// UI transport toggle's start branch or the API; focusing the pool pane
/// afterwards is a UI-handler effect, not done here.
pub(crate) fn start_song_playback(app: &mut App) -> Result<OperationOutput, OperationError> {
    let Some(song) = app.song.as_ref() else {
        return Err(validation_failed("open a song to play"));
    };
    if song.arrangement.is_empty() {
        return Err(validation_failed("the arrangement has no slots"));
    }
    let compiled = compile(song).map_err(|error| validation_failed(error.to_string()))?;
    let len = song.arrangement.len();
    let start = song.playback.play_start.min(len - 1);
    let end = song.playback.play_end.min(len - 1).max(start);
    let looping = song.playback.looping;
    app.audio.play(&compiled, start, end, 0, 0, looping);
    app.playing = PlaybackKind::Song;
    Ok(OperationOutput::App(AppOutput::PlaybackStarted {
        kind: PlaybackKind::Song,
    }))
}

/// Start (or restart) the tracker's one-pattern loop at its cursor row.
pub(crate) fn start_tracker_playback(app: &mut App) -> Result<OperationOutput, OperationError> {
    let Some(tracker) = app.tracker.as_ref() else {
        return Err(validation_failed("open the tracker to play"));
    };
    let pattern_id = tracker.pattern_id;
    let cursor = tracker.cursor_step.min(PATTERN_STEPS - 1);
    let slice_row = tracker
        .start_row
        .map_or(0, |start| start.min(cursor).min(PATTERN_STEPS - 1));
    let Some(song) = app.song.as_ref() else {
        return Err(validation_failed("open a song to play"));
    };
    let Some(pattern) = song.pattern(pattern_id) else {
        return Err(validation_failed("the pattern is missing"));
    };
    let mut one_bar = song.clone();
    one_bar.patterns = vec![pattern.clone()];
    one_bar.arrangement = vec![pattern.id];
    one_bar.playback.play_start = 0;
    one_bar.playback.play_end = 0;
    let compiled = compile(&one_bar).map_err(|error| validation_failed(error.to_string()))?;
    let start_tick = compiled
        .step_tick_offsets
        .get(slice_row)
        .copied()
        .unwrap_or(0);
    let cursor_tick = compiled
        .step_tick_offsets
        .get(cursor)
        .copied()
        .unwrap_or(start_tick);
    let seek = cursor_tick.saturating_sub(start_tick);
    app.audio.play(&compiled, 0, 0, start_tick, seek, true);
    app.playing = PlaybackKind::Tracker;
    if let Some(tracker) = app.tracker.as_mut() {
        tracker.last_played_row = Some(cursor);
    }
    Ok(OperationOutput::App(AppOutput::PlaybackStarted {
        kind: PlaybackKind::Tracker,
    }))
}

/// Stop whatever transport is running (idempotent when already stopped).
/// The tracker cursor snap and preview clearing are the shared
/// `stop_transport` behaviour the UI handlers have always used.
pub(crate) fn stop_playback(app: &mut App) -> Result<OperationOutput, OperationError> {
    let previous = app.playing;
    app.stop_transport();
    Ok(OperationOutput::App(AppOutput::PlaybackStopped {
        previous,
    }))
}

/// Read the transport kind and the song's stored looping flag.
pub(crate) fn get_playback(app: &App) -> Result<OperationOutput, OperationError> {
    Ok(OperationOutput::App(AppOutput::PlaybackState {
        kind: app.playing,
        looping: app.song.as_ref().map(|song| song.playback.looping),
    }))
}

/// Set the song's loop flag. Carve-out preserved from the manual toggle:
/// marks dirty, takes no undo snapshot, and a running song transport picks
/// the change up live at the next pass boundary. Setting the current value
/// is a no-op (no dirty marking, no summary).
pub(crate) fn set_song_looping(
    app: &mut App,
    looping: bool,
) -> Result<OperationOutput, OperationError> {
    let changed = open_song(app)?.playback.looping != looping;
    if !changed {
        return Ok(OperationOutput::App(AppOutput::SongLoopingUpdated {
            looping,
            changed: false,
        }));
    }
    open_song_mut(app)?.playback.looping = looping;
    app.mark_edited();
    if app.playing == PlaybackKind::Song && app.is_playing() {
        app.audio.set_looped(looping);
    }
    Ok(OperationOutput::App(AppOutput::SongLoopingUpdated {
        looping,
        changed: true,
    }))
}

/// Read the persisted app settings (currently only the input octave).
pub(crate) fn get_settings(app: &App) -> Result<OperationOutput, OperationError> {
    Ok(OperationOutput::App(AppOutput::SettingsSnapshot {
        input_octave: app.input_octave,
    }))
}

/// Read the open song's whole document with its saved-file binding and
/// dirty flag. Side-effect free: no snapshot, no dirty change, no summary.
pub(crate) fn get_song(app: &App) -> Result<OperationOutput, OperationError> {
    Ok(OperationOutput::App(AppOutput::SongDocument {
        filename: app.filename.clone(),
        dirty: app.dirty,
        document: open_song(app)?.clone(),
    }))
}

/// Set the input octave and persist it best-effort (the historical
/// strip-arrow behaviour). Refused inside a tracker range selection,
/// where a shift would desync the range's note-entry anchor. No undo,
/// dirty or summary.
pub(crate) fn set_input_octave(
    app: &mut App,
    input_octave: u8,
) -> Result<OperationOutput, OperationError> {
    let settings = Settings {
        version: SETTINGS_VERSION,
        input_octave,
    };
    settings
        .validate()
        .map_err(|error| validation_failed(error.to_string()))?;
    if app
        .tracker
        .as_ref()
        .is_some_and(|tracker| tracker.range_anchor.is_some())
    {
        return Err(OperationError::Forbidden {
            message: "input octave cannot change inside a tracker range selection".to_owned(),
        });
    }
    let changed = app.input_octave != input_octave;
    if !changed {
        return Ok(OperationOutput::App(AppOutput::InputOctaveSet {
            input_octave,
            changed: false,
        }));
    }
    // Mutate first, then persist best-effort — exactly the strip arrows'
    // historical behaviour: a failed settings save never blocks the shift
    // for the session, it only loses the persistence.
    app.input_octave = input_octave;
    let _ = app.settings.save(&settings);
    Ok(OperationOutput::App(AppOutput::InputOctaveSet {
        input_octave,
        changed: true,
    }))
}
