use std::time::Instant;

use super::generator_tests::generated_app;
use crate::generator::{Timing, regenerate_pattern};
use crate::model::ids::PatternId;
use crate::ui::chat::state::RunState;
use crate::ui::operations::{
    OperationOutput, OperationRequest, RegenOverrides, execute, execute_from_api,
};
use crate::ui::playback::PlaybackKind;
use crate::ui::song::SongPane;
use crate::ui::strip::{StepNote, StepView};

pub(super) fn regenerate(
    pattern_id: PatternId,
    keep_seed: bool,
    seed: Option<u64>,
    dry_run: bool,
    overrides: Option<RegenOverrides>,
) -> OperationRequest {
    OperationRequest::RegeneratePattern {
        pattern_id,
        keep_seed,
        seed,
        dry_run,
        overrides,
        freeze: Vec::new(),
    }
}

#[test]
fn explicit_seed_commits_that_seed_as_origin_and_matches_the_pure_generator() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let (pattern_before, library, chord, defaults) = {
        let song = app.song.as_ref().expect("song");
        (
            song.pattern(id).expect("pattern").clone(),
            song.libraries.clone(),
            song.libraries
                .chord(song.generator.chord)
                .expect("chord")
                .clone(),
            Timing::from(&song.generator),
        )
    };
    let params = pattern_before
        .origin
        .as_ref()
        .expect("origin")
        .params
        .clone();
    let expected = regenerate_pattern(&pattern_before, &params, &library, &chord, 77, defaults)
        .expect("direct regeneration at the explicit seed");
    let name = pattern_before.name.clone();

    let output = execute(&mut app, regenerate(id, false, Some(77), false, None))
        .expect("regenerate through operation");
    assert_eq!(
        output.summary().as_deref(),
        Some(format!("Regenerated pattern \"{name}\"").as_str())
    );
    let OperationOutput::PatternRegenerated {
        pattern_id,
        name: output_name,
        seed,
        keep_seed,
        warnings,
    } = output
    else {
        panic!("expected a committed regeneration");
    };
    assert_eq!(pattern_id, id);
    assert_eq!(output_name, name);
    assert_eq!(seed, 77);
    assert!(!keep_seed);
    assert_eq!(
        warnings,
        [format!("pattern {id} ({name}): sparse melody (3 onsets)")]
    );
    let song = app.song.as_ref().expect("song");
    let stored = song.pattern(id).expect("pattern");
    assert_eq!(stored, &expected, "explicit seed used verbatim");
    assert_eq!(stored.origin.as_ref().expect("origin").seed, 77);
    assert_eq!(app.undo.len(), 1, "one undo snapshot");
    assert!(app.dirty, "commit marks dirty");
}

#[test]
fn explicit_seed_at_u64_max_is_verbatim_and_next_reroll_wraps_to_zero() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let before = app.song.clone();

    let preview = execute(&mut app, regenerate(id, false, Some(u64::MAX), true, None))
        .expect("dry run at u64 max");
    let OperationOutput::PatternRegenerationPreviewed { seed, .. } = preview else {
        panic!("expected a dry-run preview");
    };
    assert_eq!(seed, u64::MAX);
    assert_eq!(app.song, before, "dry run changed nothing");

    let commit = execute(&mut app, regenerate(id, false, Some(u64::MAX), false, None))
        .expect("commit at u64 max");
    let OperationOutput::PatternRegenerated { seed, .. } = commit else {
        panic!("expected a committed regeneration");
    };
    assert_eq!(seed, u64::MAX);
    {
        let song = app.song.as_ref().expect("song");
        let origin = song
            .pattern(id)
            .expect("pattern")
            .origin
            .as_ref()
            .expect("origin");
        assert_eq!(origin.seed, u64::MAX);
    }
    assert_eq!(app.undo.len(), 1);

    let roll = execute(&mut app, regenerate(id, false, None, false, None))
        .expect("derived re-roll from u64 max");
    let OperationOutput::PatternRegenerated { seed, .. } = roll else {
        panic!("expected a committed regeneration");
    };
    assert_eq!(seed, 0, "origin seed + 1 wraps at the u64 boundary");
    {
        let song = app.song.as_ref().expect("song");
        let origin = song
            .pattern(id)
            .expect("pattern")
            .origin
            .as_ref()
            .expect("origin");
        assert_eq!(origin.seed, 0);
    }
    assert_eq!(app.undo.len(), 2);
}

#[test]
fn derived_seed_paths_keep_their_existing_behavior() {
    // keep_seed true reuses the stored origin seed.
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    app.song
        .as_mut()
        .expect("song")
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern")
        .origin
        .as_mut()
        .expect("origin")
        .seed = 99;
    let output =
        execute(&mut app, regenerate(id, true, None, false, None)).expect("keep-seed regeneration");
    let OperationOutput::PatternRegenerated { seed, .. } = output else {
        panic!("expected a committed regeneration");
    };
    assert_eq!(seed, 99);
    {
        let song = app.song.as_ref().expect("song");
        let origin = song
            .pattern(id)
            .expect("pattern")
            .origin
            .as_ref()
            .expect("origin");
        assert_eq!(origin.seed, 99);
    }

    // A pattern without an origin falls back to the song generator seed.
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    {
        let song = app.song.as_mut().expect("song");
        song.generator.seed = 7;
        song.patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .expect("pattern")
            .origin = None;
    }
    let preview = execute(&mut app, regenerate(id, true, None, true, None))
        .expect("dry run from generator seed");
    let OperationOutput::PatternRegenerationPreviewed { seed, .. } = preview else {
        panic!("expected a dry-run preview");
    };
    assert_eq!(seed, 7);
    let preview = execute(&mut app, regenerate(id, false, None, true, None))
        .expect("dry run re-roll from generator seed");
    let OperationOutput::PatternRegenerationPreviewed { seed, .. } = preview else {
        panic!("expected a dry-run preview");
    };
    assert_eq!(seed, 8);
    assert!(
        app.song
            .as_ref()
            .expect("song")
            .pattern(id)
            .expect("pattern")
            .origin
            .is_none(),
        "dry runs leave the origin-less pattern untouched"
    );
    let commit = execute(&mut app, regenerate(id, false, None, false, None))
        .expect("commit re-roll from generator seed");
    let OperationOutput::PatternRegenerated { seed, .. } = commit else {
        panic!("expected a committed regeneration");
    };
    assert_eq!(seed, 8);
    assert_eq!(
        app.song
            .as_ref()
            .expect("song")
            .pattern(id)
            .expect("pattern")
            .origin
            .as_ref()
            .expect("origin")
            .seed,
        8
    );
}

#[test]
fn dry_run_previews_without_any_live_side_effects_or_summary() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let name = app
        .song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern")
        .name
        .clone();
    let song_before = app.song.clone();
    let song_clone = song_before.clone().expect("song");
    app.undo.push(song_clone.clone());
    app.redo.push(song_clone);
    app.dirty = false;
    app.markers.update(Some(&StepView {
        slot: 0,
        step: 0,
        lanes: vec![(crate::model::step::Lane::Bass, StepNote::Pitch(36))],
    }));
    let markers_before = app.markers.clone();
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(id);
    app.open_tracker_for_selection();
    app.tracker.as_mut().expect("tracker").lanes = vec![crate::model::step::Lane::Melody];
    let tracker_id = app.tracker.as_ref().expect("tracker").pattern_id;
    let tracker_lanes = app.tracker.as_ref().expect("tracker").lanes.clone();
    app.playing = PlaybackKind::Song;
    app.filename = Some("PreviewSong".to_owned());
    app.chat.bound_filename = app.filename.clone();
    app.chat.run = RunState::Running {
        started_at: Instant::now(),
    };
    let history_before = app.chat.history.len();

    let output = execute_from_api(&mut app, regenerate(id, false, Some(77), true, None))
        .expect("dry run through the API entry point");
    assert_eq!(output.summary(), None, "a dry run carries no summary");
    let OperationOutput::PatternRegenerationPreviewed {
        pattern_id,
        name: output_name,
        seed,
        melody_onsets,
        melody_pitches,
        warnings,
    } = output
    else {
        panic!("expected a dry-run preview");
    };
    assert_eq!(pattern_id, id);
    assert_eq!(output_name, name);
    assert_eq!(seed, 77);
    assert_eq!(melody_onsets, 3);
    assert_eq!(melody_pitches, [28, 31]);
    assert_eq!(
        warnings,
        [format!("pattern {id} ({name}): sparse melody (3 onsets)")]
    );

    assert_eq!(app.song, song_before, "the live song is byte-identical");
    assert_eq!(app.undo.len(), 1, "undo stack untouched");
    assert_eq!(app.redo.len(), 1, "redo stack untouched");
    assert!(!app.dirty, "dirty flag untouched");
    assert_eq!(app.playing, PlaybackKind::Song, "playback still running");
    assert_eq!(app.markers, markers_before, "markers untouched");
    let tracker = app.tracker.as_ref().expect("tracker");
    assert_eq!(tracker.pattern_id, tracker_id);
    assert_eq!(tracker.lanes, tracker_lanes, "tracker lanes untouched");
    assert_eq!(
        app.chat.history.len(),
        history_before,
        "no chat-history entry"
    );
}
