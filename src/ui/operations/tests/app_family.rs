//! Playback, settings and export operation seams (ticket 07): app-state
//! operations take no snapshot, never dirty and never summarise; song
//! looping keeps its dirty-without-undo carve-out; export writes
//! atomically without touching dirty/undo.

use super::super::{
    AppOutput, ConfirmFlags, OperationClass, OperationOutput, OperationRequest, execute,
};
use super::assert_no_temp_files;
use crate::model::ids::PatternId;
use crate::model::song::Pattern;
use crate::model::step::Step;
use crate::ui::App;
use crate::ui::playback::PlaybackKind;
use crate::ui::test_support::{Call, CallLog, RecordingAudio};

fn playable_app() -> (tempfile::TempDir, App, CallLog) {
    let directory = tempfile::tempdir().expect("temp dir");
    let (audio, log) = RecordingAudio::new();
    let mut app = App::new(Box::new(audio), directory.path());
    let song = app.song.as_mut().expect("fresh song");
    song.patterns.push(Pattern {
        id: 1,
        name: "Pattern 1".to_owned(),
        chord_spans: Vec::new(),
        layout: None,
        origin: None,
        steps: vec![Step::empty(); crate::model::song::PATTERN_STEPS],
    });
    song.arrangement.push(1);
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    log.borrow_mut().clear();
    (directory, app, log)
}

#[test]
fn app_family_requests_carry_their_classification_and_name() {
    let cases = [
        (
            OperationRequest::StartSongPlayback,
            OperationClass::AppState,
            "start_song_playback",
        ),
        (
            OperationRequest::StartTrackerPlayback,
            OperationClass::AppState,
            "start_tracker_playback",
        ),
        (
            OperationRequest::StopPlayback,
            OperationClass::AppState,
            "stop_playback",
        ),
        (
            OperationRequest::GetPlayback,
            OperationClass::Read,
            "get_playback",
        ),
        (
            OperationRequest::SetSongLooping { looping: false },
            OperationClass::DocumentMutation,
            "set_song_looping",
        ),
        (
            OperationRequest::GetSettings,
            OperationClass::Read,
            "get_settings",
        ),
        (OperationRequest::GetSong, OperationClass::Read, "get_song"),
        (
            OperationRequest::SetInputOctave { input_octave: 3 },
            OperationClass::AppState,
            "set_input_octave",
        ),
        (
            OperationRequest::ListTemplates,
            OperationClass::Read,
            "list_templates",
        ),
        (
            OperationRequest::CreateTemplate {
                name: "Kit".to_owned(),
                flags: ConfirmFlags::none(),
            },
            OperationClass::FileOperation,
            "create_template",
        ),
        (
            OperationRequest::RenameTemplate {
                name: "Kit".to_owned(),
                new_name: "Kit2".to_owned(),
                flags: ConfirmFlags::none(),
            },
            OperationClass::FileOperation,
            "rename_template",
        ),
        (
            OperationRequest::DeleteTemplate {
                name: "Kit".to_owned(),
                flags: ConfirmFlags::confirmed(),
            },
            OperationClass::FileOperation,
            "delete_template",
        ),
        (
            OperationRequest::SaveTemplateFromSong {
                name: "Kit".to_owned(),
                flags: ConfirmFlags::none(),
            },
            OperationClass::FileOperation,
            "save_template_from_song",
        ),
        (
            OperationRequest::ApplyTemplate {
                name: "Kit".to_owned(),
            },
            OperationClass::DocumentMutation,
            "apply_template",
        ),
        (
            OperationRequest::ExportSong,
            OperationClass::FileOperation,
            "export_song",
        ),
        (
            OperationRequest::Undo,
            OperationClass::DocumentMutation,
            "undo",
        ),
        (
            OperationRequest::Redo,
            OperationClass::DocumentMutation,
            "redo",
        ),
    ];
    for (request, class, name) in cases {
        assert_eq!(request.classification(), class, "{name}");
        assert_eq!(request.name(), name);
    }
}

#[test]
fn start_song_playback_plays_without_undo_dirty_or_summary() {
    let (_directory, mut app, log) = playable_app();

    let output = execute(&mut app, OperationRequest::StartSongPlayback).expect("starts");

    assert_eq!(
        output,
        OperationOutput::App(AppOutput::PlaybackStarted {
            kind: PlaybackKind::Song
        })
    );
    assert_eq!(output.summary(), None, "app-state never summarises");
    assert_eq!(app.playing, PlaybackKind::Song);
    assert!(app.is_playing());
    assert!(
        log.borrow().iter().any(|call| matches!(
            call,
            Call::Play {
                start_slot: 0,
                end_slot: 0,
                looped: true,
                ..
            }
        )),
        "{:?}",
        log.borrow()
    );
    assert!(!app.dirty);
    assert!(app.undo.is_empty() && app.redo.is_empty());
}

#[test]
fn start_song_playback_refuses_no_song_and_empty_arrangement() {
    let (_directory, mut app, _log) = playable_app();
    app.song = None;
    let error = execute(&mut app, OperationRequest::StartSongPlayback).expect_err("no song");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(error.message(), "open a song to play");

    let (_directory, mut app, log) = playable_app();
    app.song.as_mut().unwrap().arrangement.clear();
    let error = execute(&mut app, OperationRequest::StartSongPlayback).expect_err("empty");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(error.message(), "the arrangement has no slots");
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(
        !log.borrow()
            .iter()
            .any(|call| matches!(call, Call::Play { .. })),
        "a refused start never reaches the audio seam"
    );
}

#[test]
fn stop_playback_stops_and_reports_what_it_found() {
    let (_directory, mut app, log) = playable_app();
    execute(&mut app, OperationRequest::StartSongPlayback).expect("starts");
    log.borrow_mut().clear();

    let output = execute(&mut app, OperationRequest::StopPlayback).expect("stops");

    assert_eq!(
        output,
        OperationOutput::App(AppOutput::PlaybackStopped {
            previous: PlaybackKind::Song
        })
    );
    assert_eq!(output.summary(), None);
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(!app.is_playing());
    assert_eq!(log.borrow().as_slice(), &[Call::Stop]);
    assert!(!app.dirty);
    assert!(app.undo.is_empty());

    let again = execute(&mut app, OperationRequest::StopPlayback).expect("idempotent");
    assert_eq!(
        again,
        OperationOutput::App(AppOutput::PlaybackStopped {
            previous: PlaybackKind::Stopped
        })
    );
}

#[test]
fn start_tracker_playback_loops_the_open_pattern_and_refuses_without_one() {
    let (_directory, mut app, log) = playable_app();
    let error = execute(&mut app, OperationRequest::StartTrackerPlayback).expect_err("no tracker");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(error.message(), "open the tracker to play");

    let pattern_id: PatternId = 1;
    crate::ui::tracker::open(&mut app, pattern_id, None);
    log.borrow_mut().clear();
    let output = execute(&mut app, OperationRequest::StartTrackerPlayback).expect("starts");

    assert_eq!(
        output,
        OperationOutput::App(AppOutput::PlaybackStarted {
            kind: PlaybackKind::Tracker
        })
    );
    assert_eq!(output.summary(), None);
    assert_eq!(app.playing, PlaybackKind::Tracker);
    assert_eq!(
        app.tracker.as_ref().unwrap().last_played_row,
        Some(0),
        "the cursor row is the stop-snap target"
    );
    assert!(
        log.borrow().iter().any(|call| matches!(
            call,
            Call::Play {
                slice_start_tick: 0,
                seek_tick: 0,
                looped: true,
                ..
            }
        )),
        "{:?}",
        log.borrow()
    );
    assert!(!app.dirty);
    assert!(app.undo.is_empty());
}

#[test]
fn set_song_looping_marks_dirty_without_undo_and_summarises_only_on_change() {
    let (_directory, mut app, log) = playable_app();
    assert!(app.song.as_ref().unwrap().playback.looping);

    let output = execute(
        &mut app,
        OperationRequest::SetSongLooping { looping: false },
    )
    .expect("turns off");
    assert_eq!(
        output,
        OperationOutput::App(AppOutput::SongLoopingUpdated {
            looping: false,
            changed: true
        })
    );
    assert_eq!(output.summary().as_deref(), Some("Turned song looping off"));
    assert!(!app.song.as_ref().unwrap().playback.looping);
    assert!(app.dirty, "the looping carve-out marks dirty");
    assert!(app.undo.is_empty(), "…but takes no undo snapshot");

    app.dirty = false;
    let same = execute(
        &mut app,
        OperationRequest::SetSongLooping { looping: false },
    )
    .expect("same value");
    assert_eq!(
        same,
        OperationOutput::App(AppOutput::SongLoopingUpdated {
            looping: false,
            changed: false
        })
    );
    assert_eq!(same.summary(), None);
    assert!(!app.dirty, "an unchanged set is a true no-op");

    // A running song transport picks the change up live, without restart.
    execute(&mut app, OperationRequest::StartSongPlayback).expect("starts");
    log.borrow_mut().clear();
    execute(&mut app, OperationRequest::SetSongLooping { looping: true }).expect("turns on");
    assert_eq!(app.playing, PlaybackKind::Song);
    assert_eq!(log.borrow().as_slice(), &[Call::SetLooped(true)]);

    app.song = None;
    let error =
        execute(&mut app, OperationRequest::SetSongLooping { looping: true }).expect_err("no song");
    assert_eq!(error.code(), "not_found");
}

#[test]
fn set_input_octave_persists_without_dirty_undo_or_summary() {
    let (directory, mut app, _log) = playable_app();
    assert_eq!(app.input_octave(), 2);

    let output = execute(
        &mut app,
        OperationRequest::SetInputOctave { input_octave: 4 },
    )
    .expect("sets");
    assert_eq!(
        output,
        OperationOutput::App(AppOutput::InputOctaveSet {
            input_octave: 4,
            changed: true
        })
    );
    assert_eq!(output.summary(), None);
    assert_eq!(app.input_octave(), 4);
    assert!(!app.dirty);
    assert!(app.undo.is_empty());
    let store = crate::storage::SettingsStore::new(
        directory.path().join(crate::storage::SETTINGS_FILE_NAME),
    );
    assert_eq!(
        store.load().input_octave,
        4,
        "persisted to the settings file"
    );

    let same = execute(
        &mut app,
        OperationRequest::SetInputOctave { input_octave: 4 },
    )
    .expect("same value");
    assert_eq!(
        same,
        OperationOutput::App(AppOutput::InputOctaveSet {
            input_octave: 4,
            changed: false
        })
    );

    let error = execute(
        &mut app,
        OperationRequest::SetInputOctave { input_octave: 5 },
    )
    .expect_err("out of range");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(app.input_octave(), 4, "a refused set changes nothing");
}

#[test]
fn set_input_octave_is_refused_inside_a_tracker_range_selection() {
    let (_directory, mut app, _log) = playable_app();
    crate::ui::tracker::open(&mut app, 1, None);
    app.tracker.as_mut().unwrap().range_anchor = Some((1, 0));

    let error = execute(
        &mut app,
        OperationRequest::SetInputOctave { input_octave: 3 },
    )
    .expect_err("refused in a range");
    assert_eq!(error.code(), "forbidden");
    assert_eq!(app.input_octave(), 2);

    app.tracker.as_mut().unwrap().range_anchor = None;
    execute(
        &mut app,
        OperationRequest::SetInputOctave { input_octave: 3 },
    )
    .expect("shifts once the range is gone");
    assert_eq!(app.input_octave(), 3);
}

#[test]
fn playback_and_settings_reads_are_side_effect_free() {
    let (_directory, mut app, _log) = playable_app();

    let playback = execute(&mut app, OperationRequest::GetPlayback).expect("reads");
    assert_eq!(
        playback,
        OperationOutput::App(AppOutput::PlaybackState {
            kind: PlaybackKind::Stopped,
            looping: Some(true),
        })
    );
    assert_eq!(playback.summary(), None);

    let settings = execute(&mut app, OperationRequest::GetSettings).expect("reads");
    assert_eq!(
        settings,
        OperationOutput::App(AppOutput::SettingsSnapshot { input_octave: 2 })
    );
    assert_eq!(settings.summary(), None);

    assert!(!app.dirty);
    assert!(app.undo.is_empty() && app.redo.is_empty());

    app.song = None;
    let playback = execute(&mut app, OperationRequest::GetPlayback).expect("reads");
    assert_eq!(
        playback,
        OperationOutput::App(AppOutput::PlaybackState {
            kind: PlaybackKind::Stopped,
            looping: None,
        })
    );
}

fn export_path(directory: &std::path::Path) -> std::path::PathBuf {
    directory.join("export").join("music.json")
}

#[test]
fn export_song_writes_atomically_without_dirty_or_undo() {
    let (directory, mut app, _log) = playable_app();
    app.dirty = true;

    let output = execute(&mut app, OperationRequest::ExportSong).expect("exports");

    assert_eq!(
        output,
        OperationOutput::App(AppOutput::SongExported {
            bars: 1,
            patterns: 1
        })
    );
    assert_eq!(
        output.summary().as_deref(),
        Some("Exported song to export/music.json")
    );
    let bytes = std::fs::read(export_path(directory.path())).expect("export file");
    assert!(bytes.ends_with(b"\n"), "pretty JSON plus trailing newline");
    let parsed: serde_json::Value = serde_json::from_slice(&bytes).expect("export parses");
    assert_eq!(parsed.as_array().unwrap().len(), 4, "four channels");
    assert!(app.dirty, "export neither marks nor clears dirty");
    assert!(app.undo.is_empty());
    assert_no_temp_files(&directory.path().join("export"));
}

#[test]
fn export_song_failures_keep_the_previous_file_byte_identical() {
    let (directory, mut app, _log) = playable_app();
    execute(&mut app, OperationRequest::ExportSong).expect("seed export");
    let previous = std::fs::read(export_path(directory.path())).unwrap();

    app.song.as_mut().unwrap().arrangement.clear();
    let error = execute(&mut app, OperationRequest::ExportSong).expect_err("no slots");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(error.message(), "arrangement has no slots");
    assert_eq!(
        std::fs::read(export_path(directory.path())).unwrap(),
        previous
    );

    let song = app.song.as_mut().unwrap();
    song.patterns.clear();
    song.arrangement.push(1);
    let error = execute(&mut app, OperationRequest::ExportSong).expect_err("no patterns");
    assert_eq!(error.message(), "pool has no patterns");
    assert_eq!(
        std::fs::read(export_path(directory.path())).unwrap(),
        previous
    );

    let (_directory, mut app, _log) = playable_app();
    app.song = None;
    let error = execute(&mut app, OperationRequest::ExportSong).expect_err("no song");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(error.message(), "open a song to export");
}

#[test]
fn a_failed_export_write_leaves_the_previous_file_byte_identical() {
    let (directory, mut app, _log) = playable_app();
    execute(&mut app, OperationRequest::ExportSong).expect("seed export");
    let previous = std::fs::read(export_path(directory.path())).unwrap();

    // A directory at the atomic temp path makes the write step fail.
    std::fs::create_dir_all(export_path(directory.path()).with_extension("json.tmp"))
        .expect("temp-path blocker");
    app.song.as_mut().unwrap().metadata.title = "Changed".to_owned();

    let error = execute(&mut app, OperationRequest::ExportSong).expect_err("write fails");
    assert_eq!(error.code(), "io_error");
    assert!(
        error.message().starts_with("export failed:"),
        "{}",
        error.message()
    );
    assert_eq!(
        std::fs::read(export_path(directory.path())).unwrap(),
        previous
    );
}

/// The strip arrows' historical persist behaviour, restored after review:
/// the in-memory octave shifts even when the settings save fails.
#[test]
fn set_input_octave_still_shifts_when_the_settings_save_fails() {
    let (directory, mut app, _log) = playable_app();
    // A directory at the atomic temp path makes the settings save fail.
    std::fs::create_dir(directory.path().join(".bgmrat-settings.tmp")).expect("temp blocker");

    let output = execute(
        &mut app,
        OperationRequest::SetInputOctave { input_octave: 3 },
    )
    .expect("the shift succeeds for the session");

    assert_eq!(
        output,
        OperationOutput::App(AppOutput::InputOctaveSet {
            input_octave: 3,
            changed: true
        })
    );
    assert_eq!(
        app.input_octave(),
        3,
        "shifted in memory despite the failed save"
    );
    let store = crate::storage::SettingsStore::new(
        directory.path().join(crate::storage::SETTINGS_FILE_NAME),
    );
    assert_eq!(
        store.load().input_octave,
        2,
        "the failed save persisted nothing"
    );
}
