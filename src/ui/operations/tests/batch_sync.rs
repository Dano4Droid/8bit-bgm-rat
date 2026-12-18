//! `apply_ops` commit sync at the operation seam: the one consolidated
//! replay of every live view/playback side effect a changed batch commits.

use super::super::{ConfirmFlags, OperationOutput, OperationRequest, execute};
use super::batch_support::{BatchApp, batch_app, clean_baseline, run, song};
use crate::audio::StepPosition;
use crate::model::step::Lane;
use crate::ui::App;
use crate::ui::library::Page;
use crate::ui::operations::LibraryKind;
use crate::ui::playback::PlaybackKind;
use crate::ui::song::SongPane;
use crate::ui::strip::{StepNote, StepView};
use crate::ui::test_support::Call;

/// Replace the song with a full generator run and reset the bookkeeping.
fn generated(app: &mut App) {
    let song = app.song.as_ref().expect("song").clone();
    let generated =
        crate::generator::generate_song(&song.generator, &song.libraries).expect("generates");
    let speed = generated.timing.speed;
    app.apply_generated_song(generated.patterns, generated.arrangement, speed);
    clean_baseline(app);
}

#[test]
fn changed_batch_syncs_live_audio_stops_playback_and_clears_markers() {
    let BatchApp {
        mut app,
        id,
        log,
        position,
        ..
    } = batch_app();
    app.song.as_mut().expect("song").arrangement = vec![id];
    app.playing = PlaybackKind::Song;
    position.replace(Some(StepPosition { slot: 0, step: 0 }));
    app.markers.update(Some(&StepView {
        slot: 0,
        step: 0,
        lanes: vec![(Lane::Bass, StepNote::Pitch(36))],
    }));
    let seen = log.borrow().len();
    run(
        &mut app,
        vec![OperationRequest::RenamePattern {
            pattern_id: id,
            name: "Lead".to_owned(),
        }],
    )
    .expect("batch runs");

    let calls: Vec<Call> = log.borrow()[seen..].to_vec();
    assert!(
        calls.iter().any(|call| matches!(call, Call::Library(_))),
        "audio library refreshed: {calls:?}"
    );
    assert!(
        calls.iter().any(|call| matches!(call, Call::SetLooped(_))),
        "looping flag refreshed: {calls:?}"
    );
    assert!(
        calls.iter().any(|call| matches!(call, Call::Stop)),
        "transport stopped: {calls:?}"
    );
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(
        app.markers
            .encodings()
            .iter()
            .all(|(lane, _)| *lane != Lane::Bass)
    );
}

#[test]
fn play_range_and_regeneration_changes_stop_the_song_transport() {
    let BatchApp {
        mut app,
        id,
        log,
        position,
        ..
    } = batch_app();
    {
        let document = app.song.as_mut().expect("song");
        document.arrangement = vec![id, id];
        document.playback.play_start = 0;
        document.playback.play_end = 1;
    }
    app.playing = PlaybackKind::Song;
    position.replace(Some(StepPosition { slot: 0, step: 0 }));
    let seen = log.borrow().len();
    run(
        &mut app,
        vec![OperationRequest::SetPlayRange {
            play_start: None,
            play_end: Some(0),
        }],
    )
    .expect("batch runs");
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(
        log.borrow()[seen..]
            .iter()
            .any(|call| matches!(call, Call::Stop)),
        "a changed play range stops the transport"
    );

    // Regeneration mid-play never leaves the transport over rewritten steps.
    generated(&mut app);
    let id = song(&app).patterns[0].id;
    app.playing = PlaybackKind::Song;
    position.replace(Some(StepPosition { slot: 0, step: 0 }));
    let seen = log.borrow().len();
    run(
        &mut app,
        vec![
            OperationRequest::RegeneratePattern {
                pattern_id: id,
                keep_seed: false,
                seed: None,
                dry_run: false,
                overrides: None,
                freeze: Vec::new(),
            },
            OperationRequest::RenamePattern {
                pattern_id: id,
                name: "Regenerated".to_owned(),
            },
        ],
    )
    .expect("regeneration batch runs");
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(
        log.borrow()[seen..]
            .iter()
            .any(|call| matches!(call, Call::Stop)),
        "a changed regeneration stops the transport"
    );
}

#[test]
fn tracker_transport_stops_on_a_changed_batch() {
    let BatchApp {
        mut app,
        id,
        log,
        position,
        ..
    } = batch_app();
    app.song.as_mut().expect("song").arrangement = vec![id];
    app.playing = PlaybackKind::Tracker;
    position.replace(Some(StepPosition { slot: 0, step: 0 }));
    let seen = log.borrow().len();
    run(
        &mut app,
        vec![OperationRequest::RenamePattern {
            pattern_id: id,
            name: "Lead".to_owned(),
        }],
    )
    .expect("batch runs");
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(
        log.borrow()[seen..]
            .iter()
            .any(|call| matches!(call, Call::Stop)),
        "a changed batch stops the tracker transport"
    );
}

#[test]
fn changed_transpose_inside_a_batch_refreshes_the_trackers_lanes() {
    let BatchApp { mut app, .. } = batch_app();
    generated(&mut app);
    let id = song(&app).patterns[0].id;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(id);
    app.open_tracker_for_selection();
    app.tracker.as_mut().expect("tracker").lanes = vec![Lane::Melody];
    let previous = song(&app).generator.transpose;
    let transpose = if previous < 6 {
        previous + 1
    } else {
        previous - 1
    };
    clean_baseline(&mut app);
    run(
        &mut app,
        vec![OperationRequest::CommitTranspose {
            transpose,
            keep_notes: true,
            pattern_id: None,
        }],
    )
    .expect("transpose batch runs");
    assert_eq!(song(&app).generator.transpose, transpose);
    assert!(app.tracker.as_ref().expect("tracker").lanes.len() > 1);
}

#[test]
fn batch_generation_resets_pool_selection_and_song_scrolls() {
    let BatchApp { mut app, .. } = batch_app();
    generated(&mut app);
    let mut generator = song(&app).generator.clone();
    generator.seed ^= 0x9E37_79B9_7F4A_7C15;
    app.pool_selection = None;
    app.arrangement_selection = 3;
    app.song_pool_scroll = 4;
    app.song_arrangement_scroll = 5;
    run(
        &mut app,
        vec![OperationRequest::GenerateSong {
            generator: Some(generator),
            flags: ConfirmFlags::confirmed(),
        }],
    )
    .expect("generation batch runs");
    let first = song(&app).patterns.first().map(|pattern| pattern.id);
    assert_eq!(app.pool_selection, first);
    assert_eq!(app.arrangement_selection, 0);
    assert_eq!(app.song_pool_scroll, 0);
    assert_eq!(app.song_arrangement_scroll, 0);
    assert_eq!(app.undo.len(), 1);
}

#[test]
fn regeneration_inside_a_batch_refreshes_the_open_tracker_lanes() {
    let BatchApp { mut app, .. } = batch_app();
    generated(&mut app);
    let id = song(&app).patterns[0].id;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(id);
    app.open_tracker_for_selection();
    assert!(app.tracker.is_some(), "tracker opens");
    app.tracker.as_mut().expect("tracker").lanes = vec![Lane::Melody];
    clean_baseline(&mut app);
    run(
        &mut app,
        vec![
            OperationRequest::RegeneratePattern {
                pattern_id: id,
                keep_seed: false,
                seed: None,
                dry_run: false,
                overrides: None,
                freeze: Vec::new(),
            },
            OperationRequest::RenamePattern {
                pattern_id: id,
                name: "Regenerated".to_owned(),
            },
        ],
    )
    .expect("batch runs");
    assert!(
        app.tracker.as_ref().expect("tracker").lanes.len() > 1,
        "the displayed lanes were rebuilt"
    );
}

#[test]
fn layout_update_inside_a_batch_refreshes_the_trackers_displayed_lanes() {
    let BatchApp { mut app, .. } = batch_app();
    generated(&mut app);
    let id = song(&app).patterns[0].id;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(id);
    app.open_tracker_for_selection();
    app.tracker.as_mut().expect("tracker").lanes = vec![Lane::Melody];
    let current = song(&app).pattern(id).expect("pattern").layout;
    let layout = crate::model::layout::Layout::ALL
        .iter()
        .copied()
        .find(|candidate| Some(*candidate) != current)
        .expect("another legal layout");
    clean_baseline(&mut app);
    run(
        &mut app,
        vec![OperationRequest::SetPatternLayout {
            pattern_id: id,
            layout: Some(layout),
        }],
    )
    .expect("batch runs");
    assert!(app.tracker.as_ref().expect("tracker").lanes.len() > 1);
}

#[test]
fn pattern_deletion_inside_a_batch_repairs_the_selections() {
    let BatchApp { mut app, id, .. } = batch_app();
    execute(&mut app, OperationRequest::NewPattern { name: None }).expect("second pattern");
    let second = song(&app).patterns[1].id;
    app.song.as_mut().expect("song").arrangement = vec![id];
    clean_baseline(&mut app);
    app.pool_selection = Some(id);
    app.arrangement_selection = 4;
    run(
        &mut app,
        vec![OperationRequest::DeletePattern {
            pattern_id: id,
            flags: ConfirmFlags::confirmed(),
        }],
    )
    .expect("batch runs");
    assert_eq!(app.pool_selection, Some(second));
    assert_eq!(app.arrangement_selection, 0);
}

#[test]
fn library_deletion_inside_a_batch_clamps_the_library_cursor() {
    let BatchApp { mut app, .. } = batch_app();
    let added = execute(
        &mut app,
        OperationRequest::AddLibraryItem {
            kind: LibraryKind::Tones,
        },
    )
    .expect("tone added");
    let OperationOutput::LibraryItemAdded { id, .. } = added else {
        panic!("expected an added tone");
    };
    let page = LibraryKind::Tones.page();
    app.library.page = page;
    let len = page.len(app.library());
    app.library.item = len - 1;
    clean_baseline(&mut app);
    run(
        &mut app,
        vec![OperationRequest::DeleteLibraryItem {
            kind: LibraryKind::Tones,
            id,
        }],
    )
    .expect("batch runs");
    assert_eq!(app.library.item, page.len(app.library()) - 1);
}

#[test]
fn template_apply_inside_a_batch_stops_the_live_library_preview() {
    let BatchApp { mut app, .. } = batch_app();
    let mut libraries = song(&app).libraries.clone();
    let sustain = libraries.tones[0].sustain;
    libraries.tones[0].sustain = if sustain < 100 {
        sustain + 1
    } else {
        sustain - 1
    };
    let path = crate::storage::template_path(&app.dir, "Kit");
    std::fs::create_dir_all(path.parent().expect("templates dir")).expect("dirs");
    crate::storage::save_template(&path, &crate::model::template::Template::new(libraries))
        .expect("template saved");

    app.preview = Some(crate::ui::library::PreviewState {
        page: Page::Drums,
        item: 0,
        row: 0,
        pattern: song(&app).patterns[0].clone(),
    });
    app.playing = PlaybackKind::Preview;
    run(
        &mut app,
        vec![OperationRequest::ApplyTemplate {
            name: "Kit".to_owned(),
        }],
    )
    .expect("batch applies the template");
    assert!(app.preview.is_none(), "the preview stopped");
    assert_eq!(app.playing, PlaybackKind::Stopped);
}
