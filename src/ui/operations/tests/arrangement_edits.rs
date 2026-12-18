//! Arrangement, play-range and song-BPM edits (ticket 05): undo/dirty
//! carve-outs, summaries and structured errors at the operation seam.

use super::{app_with_pattern, pattern_name};
use crate::model::ids::PatternId;
use crate::ui::operations::{OperationOutput, OperationRequest, execute};

fn arrangement(app: &crate::ui::App) -> Vec<PatternId> {
    app.song.as_ref().expect("song").arrangement.clone()
}

fn reference_twice(app: &mut crate::ui::App, id: PatternId) {
    let song = app.song.as_mut().expect("song");
    song.arrangement.clone_from(&vec![id, id]);
    song.playback.play_start = 0;
    song.playback.play_end = 1;
}

#[test]
fn inserting_the_first_reference_stores_the_zero_range() {
    let (_directory, mut app, id) = app_with_pattern();

    let output = execute(
        &mut app,
        OperationRequest::InsertArrangementReference {
            pattern_id: id,
            slot: 0,
        },
    )
    .expect("insert succeeds");

    assert_eq!(arrangement(&app), [id]);
    let song = app.song.as_ref().expect("song");
    assert_eq!((song.playback.play_start, song.playback.play_end), (0, 0));
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    let name = pattern_name(&app, id);
    assert_eq!(
        output.summary(),
        Some(format!("Inserted pattern \"{name}\" at arrangement slot 0"))
    );

    let error = execute(
        &mut app,
        OperationRequest::InsertArrangementReference {
            pattern_id: id,
            slot: 2,
        },
    )
    .expect_err("slot past the end refuses");
    assert_eq!(error.code(), "validation_failed");
    let error = execute(
        &mut app,
        OperationRequest::InsertArrangementReference {
            pattern_id: 999,
            slot: 0,
        },
    )
    .expect_err("missing pattern refuses");
    assert_eq!(error.code(), "not_found");
    assert_eq!(app.undo.len(), 1, "refused inserts take no snapshot");
}

#[test]
fn inserting_inside_a_whole_range_extends_the_end_handle() {
    let (_directory, mut app, id) = app_with_pattern();
    reference_twice(&mut app, id);

    execute(
        &mut app,
        OperationRequest::InsertArrangementReference {
            pattern_id: id,
            slot: 0,
        },
    )
    .expect("insert succeeds");

    let song = app.song.as_ref().expect("song");
    assert_eq!(song.arrangement.len(), 3);
    assert_eq!(
        (song.playback.play_start, song.playback.play_end),
        (0, 2),
        "the whole arrangement stays whole"
    );
}

#[test]
fn replacing_a_reference_noops_on_the_same_pattern_and_inserts_when_empty() {
    let (_directory, mut app, id) = app_with_pattern();

    // An empty arrangement falls back to the insert path, as the UI does.
    let output = execute(
        &mut app,
        OperationRequest::ReplaceArrangementReference {
            pattern_id: id,
            slot: 0,
        },
    )
    .expect("replace on empty inserts");
    let OperationOutput::ArrangementReferenceReplaced {
        inserted,
        changed,
        previous_pattern_id,
        ..
    } = &output
    else {
        panic!("expected a replace result, got {output:?}");
    };
    assert!(*inserted && *changed);
    assert_eq!(*previous_pattern_id, None);
    assert_eq!(arrangement(&app), [id]);
    assert_eq!(app.undo.len(), 1);

    // Replacing a slot with the pattern it already holds is a true no-op.
    let output = execute(
        &mut app,
        OperationRequest::ReplaceArrangementReference {
            pattern_id: id,
            slot: 0,
        },
    )
    .expect("same-pattern replace succeeds");
    let OperationOutput::ArrangementReferenceReplaced { changed, .. } = &output else {
        panic!("expected a replace result");
    };
    assert!(!changed);
    assert!(output.summary().is_none());
    assert_eq!(app.undo.len(), 1, "no snapshot for a no-op replace");

    let second = match execute(&mut app, OperationRequest::NewPattern { name: None })
        .expect("second pattern")
    {
        OperationOutput::PatternCreated { pattern_id, .. } => pattern_id,
        other => panic!("expected created, got {other:?}"),
    };
    let output = execute(
        &mut app,
        OperationRequest::ReplaceArrangementReference {
            pattern_id: second,
            slot: 0,
        },
    )
    .expect("replace succeeds");
    let OperationOutput::ArrangementReferenceReplaced {
        previous_pattern_id,
        changed,
        ..
    } = &output
    else {
        panic!("expected a replace result");
    };
    assert_eq!(*previous_pattern_id, Some(id));
    assert!(changed);
    assert_eq!(arrangement(&app), [second]);

    let error = execute(
        &mut app,
        OperationRequest::ReplaceArrangementReference {
            pattern_id: second,
            slot: 5,
        },
    )
    .expect_err("slot past the end refuses");
    assert_eq!(error.code(), "validation_failed");
}

#[test]
fn duplicating_a_slot_as_a_reference_copies_the_reference_after_it() {
    let (_directory, mut app, id) = app_with_pattern();
    reference_twice(&mut app, id);
    app.undo.clear();
    app.dirty = false;

    let output = execute(
        &mut app,
        OperationRequest::DuplicateArrangementSlot { slot: 0 },
    )
    .expect("duplicate succeeds");

    assert_eq!(arrangement(&app), [id, id, id]);
    let OperationOutput::ArrangementSlotDuplicated { slot, .. } = &output else {
        panic!("expected a duplicated result, got {output:?}");
    };
    assert_eq!(*slot, 1);
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert!(output.summary().is_some());

    let error = execute(
        &mut app,
        OperationRequest::DuplicateArrangementSlot { slot: 9 },
    )
    .expect_err("missing slot refuses");
    assert_eq!(error.code(), "validation_failed");
}

#[test]
fn duplicating_a_slot_as_a_pattern_clones_and_references_it() {
    let (_directory, mut app, id) = app_with_pattern();
    reference_twice(&mut app, id);
    app.undo.clear();
    app.dirty = false;
    let source_name = pattern_name(&app, id);

    let output = execute(
        &mut app,
        OperationRequest::DuplicateArrangementSlotAsPattern { slot: 1 },
    )
    .expect("duplicate-as-pattern succeeds");

    let OperationOutput::ArrangementSlotDuplicatedAsPattern {
        pattern_id,
        name,
        slot,
        source_pattern_id,
        ..
    } = &output
    else {
        panic!("expected a duplicated-as-pattern result, got {output:?}");
    };
    assert_eq!(*source_pattern_id, id);
    assert_eq!(name, &format!("{source_name}*"));
    assert_eq!(*slot, 2);
    assert_eq!(arrangement(&app), [id, id, *pattern_id]);
    assert_eq!(pattern_name(&app, *pattern_id), *name);
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert_eq!(
        output.summary(),
        Some(format!(
            "Duplicated arrangement slot 1 as pattern \"{name}\""
        ))
    );
}

#[test]
fn removing_a_slot_clamps_the_play_range_into_the_arrangement() {
    let (_directory, mut app, id) = app_with_pattern();
    reference_twice(&mut app, id);
    app.undo.clear();
    app.dirty = false;
    let name = pattern_name(&app, id);

    let output = execute(
        &mut app,
        OperationRequest::RemoveArrangementSlot { slot: 1 },
    )
    .expect("remove succeeds");
    assert_eq!(arrangement(&app), [id]);
    let song = app.song.as_ref().expect("song");
    assert_eq!(
        (song.playback.play_start, song.playback.play_end),
        (0, 0),
        "the end handle clamps onto the surviving slot"
    );
    assert_eq!(
        output.summary(),
        Some(format!("Removed arrangement slot 1 (pattern \"{name}\")"))
    );

    execute(
        &mut app,
        OperationRequest::RemoveArrangementSlot { slot: 0 },
    )
    .expect("removing the last slot succeeds");
    let song = app.song.as_ref().expect("song");
    assert!(song.arrangement.is_empty());
    assert_eq!((song.playback.play_start, song.playback.play_end), (0, 0));

    let error = execute(
        &mut app,
        OperationRequest::RemoveArrangementSlot { slot: 0 },
    )
    .expect_err("empty arrangement has no slot to remove");
    assert_eq!(error.code(), "validation_failed");
}

#[test]
fn moving_a_slot_swaps_it_with_the_target_slot() {
    let (_directory, mut app, first) = app_with_pattern();
    let second = match execute(&mut app, OperationRequest::NewPattern { name: None })
        .expect("second pattern")
    {
        OperationOutput::PatternCreated { pattern_id, .. } => pattern_id,
        other => panic!("expected created, got {other:?}"),
    };
    let third = match execute(&mut app, OperationRequest::NewPattern { name: None })
        .expect("third pattern")
    {
        OperationOutput::PatternCreated { pattern_id, .. } => pattern_id,
        other => panic!("expected created, got {other:?}"),
    };
    app.song
        .as_mut()
        .expect("song")
        .arrangement
        .clone_from(&vec![first, second, third]);
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;

    // The manual move swaps slots rather than remove-inserting.
    execute(
        &mut app,
        OperationRequest::MoveArrangementSlot { slot: 0, to: 2 },
    )
    .expect("move succeeds");
    assert_eq!(arrangement(&app), [third, second, first]);
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);

    let output = execute(
        &mut app,
        OperationRequest::MoveArrangementSlot { slot: 1, to: 1 },
    )
    .expect("same-slot move succeeds");
    assert_eq!(output.summary(), None);
    assert_eq!(app.undo.len(), 1, "a clamped-end move takes no snapshot");

    let error = execute(
        &mut app,
        OperationRequest::MoveArrangementSlot { slot: 0, to: 3 },
    )
    .expect_err("target past the end refuses");
    assert_eq!(error.code(), "validation_failed");
}

#[test]
fn setting_the_play_range_clamps_handles_and_marks_dirty_only_on_change_without_a_snapshot() {
    let (_directory, mut app, id) = app_with_pattern();
    reference_twice(&mut app, id);
    app.undo.clear();
    app.dirty = false;
    app.set_status("pending");
    app.export_summary = Some(crate::ui::export::summary(app.song.as_ref()));

    let output = execute(
        &mut app,
        OperationRequest::SetPlayRange {
            play_start: Some(1),
            play_end: None,
        },
    )
    .expect("set start succeeds");
    let OperationOutput::PlayRangeUpdated {
        play_start,
        play_end,
        changed,
    } = &output
    else {
        panic!("expected a play-range result, got {output:?}");
    };
    assert_eq!((*play_start, *play_end, *changed), (1, 1, true));
    assert!(app.dirty, "a changed range marks dirty");
    assert_eq!(
        app.status_message(),
        None,
        "a changed range clears the status line"
    );
    assert_eq!(
        app.export_summary, None,
        "a changed range clears the export summary"
    );
    assert!(app.undo.is_empty(), "the carve-out takes no snapshot");
    assert_eq!(output.summary().as_deref(), Some("Set play range 1-1"));

    // Re-setting the same handle is a no-op: it reports no change, leaves the
    // dirty flag, status line and export summary untouched, and takes no
    // snapshot.
    app.dirty = false;
    app.set_status("pending");
    let export_before = Some(crate::ui::export::summary(app.song.as_ref()));
    app.export_summary = export_before.clone();
    let output = execute(
        &mut app,
        OperationRequest::SetPlayRange {
            play_start: Some(1),
            play_end: None,
        },
    )
    .expect("same start succeeds");
    let OperationOutput::PlayRangeUpdated { changed, .. } = &output else {
        panic!("expected a play-range result, got {output:?}");
    };
    assert!(!changed);
    assert_eq!(output.summary(), None);
    assert!(!app.dirty, "a no-op leaves the song clean");
    assert_eq!(app.status_message(), Some("pending"));
    assert_eq!(app.export_summary, export_before);
    assert!(app.undo.is_empty());

    // Handles clamp into the arrangement instead of refusing.
    let output = execute(
        &mut app,
        OperationRequest::SetPlayRange {
            play_start: Some(99),
            play_end: Some(99),
        },
    )
    .expect("oversized handles clamp");
    let OperationOutput::PlayRangeUpdated {
        play_start,
        play_end,
        ..
    } = output
    else {
        panic!("expected a play-range result");
    };
    assert_eq!((play_start, play_end), (1, 1));
}

#[test]
fn resetting_the_play_range_restores_the_whole_arrangement() {
    let (_directory, mut app, id) = app_with_pattern();
    reference_twice(&mut app, id);
    app.song.as_mut().expect("song").playback.play_start = 1;
    app.undo.clear();
    app.dirty = false;
    app.set_status("pending");
    app.export_summary = Some(crate::ui::export::summary(app.song.as_ref()));

    let output = execute(&mut app, OperationRequest::ResetPlayRange).expect("reset succeeds");
    let song = app.song.as_ref().expect("song");
    assert_eq!((song.playback.play_start, song.playback.play_end), (0, 1));
    assert!(app.dirty);
    assert_eq!(app.status_message(), None);
    assert_eq!(app.export_summary, None);
    assert!(app.undo.is_empty(), "reset is the no-snapshot carve-out");
    assert_eq!(output.summary().as_deref(), Some("Set play range 0-1"));
}

#[test]
fn no_op_play_range_set_and_reset_leave_the_song_clean_and_playing() {
    let (_directory, mut app, id) = app_with_pattern();
    reference_twice(&mut app, id);
    app.undo.clear();
    app.dirty = false;
    app.set_status("pending");
    let export_before = Some(crate::ui::export::summary(app.song.as_ref()));
    app.export_summary = export_before.clone();
    app.toggle_song_transport();
    assert!(app.is_playing(), "the song transport is running");

    let output = execute(
        &mut app,
        OperationRequest::SetPlayRange {
            play_start: Some(0),
            play_end: Some(1),
        },
    )
    .expect("same range succeeds");
    let OperationOutput::PlayRangeUpdated {
        play_start,
        play_end,
        changed,
    } = &output
    else {
        panic!("expected a play-range result, got {output:?}");
    };
    assert_eq!((*play_start, *play_end, *changed), (0, 1, false));
    assert_eq!(output.summary(), None);
    assert!(!app.dirty, "a no-op set leaves the song clean");
    assert_eq!(app.status_message(), Some("pending"));
    assert_eq!(app.export_summary, export_before);
    assert!(app.undo.is_empty(), "no-ops take no snapshot");
    assert!(app.is_playing(), "a no-op set does not stop playback");

    let output = execute(&mut app, OperationRequest::ResetPlayRange).expect("already-full reset");
    let OperationOutput::PlayRangeUpdated {
        play_start,
        play_end,
        changed,
    } = &output
    else {
        panic!("expected a play-range result, got {output:?}");
    };
    assert_eq!((*play_start, *play_end, *changed), (0, 1, false));
    assert_eq!(output.summary(), None);
    assert!(!app.dirty, "a no-op reset leaves the song clean");
    assert_eq!(app.status_message(), Some("pending"));
    assert_eq!(app.export_summary, export_before);
    assert!(app.undo.is_empty());
    assert!(app.is_playing(), "a no-op reset does not stop playback");
}

#[test]
fn manual_gui_play_range_handlers_keep_their_dirty_no_op_behavior() {
    let (_directory, mut app, id) = app_with_pattern();
    reference_twice(&mut app, id);
    app.undo.clear();
    app.dirty = false;
    app.set_status("pending");
    app.export_summary = Some(crate::ui::export::summary(app.song.as_ref()));

    app.reset_play_range();

    assert!(app.dirty, "the manual GUI reset path still marks dirty");
    assert_eq!(app.status_message(), None);
    assert_eq!(app.export_summary, None);
    assert!(app.undo.is_empty(), "manual reset takes no snapshot");

    for (label, action) in [
        (
            "set start",
            (|app: &mut crate::ui::App| app.set_play_start(0)) as fn(&mut crate::ui::App),
        ),
        ("set end", |app: &mut crate::ui::App| app.set_play_end(1)),
    ] {
        app.dirty = false;
        app.set_status("pending");
        app.export_summary = Some(crate::ui::export::summary(app.song.as_ref()));
        action(&mut app);
        assert!(app.dirty, "manual handle {label} still marks dirty");
        assert_eq!(app.status_message(), None);
        assert_eq!(app.export_summary, None);
        assert!(
            app.undo.is_empty(),
            "manual handle {label} takes no snapshot"
        );
    }

    // An empty arrangement was and remains a silent early return.
    let (_empty_directory, mut empty_app, _id) = app_with_pattern();
    empty_app.set_play_start(0);
    empty_app.set_play_end(0);
    assert!(
        !empty_app.dirty,
        "empty-arrangement handle edits stay clean"
    );
}

#[test]
fn a_changed_play_range_stops_a_running_song_transport() {
    let (_directory, mut app, id) = app_with_pattern();
    reference_twice(&mut app, id);
    app.dirty = false;
    app.set_status("pending");
    app.export_summary = Some(crate::ui::export::summary(app.song.as_ref()));
    app.toggle_song_transport();
    assert!(app.is_playing(), "the song transport is running");

    execute(
        &mut app,
        OperationRequest::SetPlayRange {
            play_start: Some(1),
            play_end: None,
        },
    )
    .expect("range change succeeds");
    assert!(!app.is_playing(), "a changed range stops playback");
    assert!(app.dirty, "a changed range marks dirty");
    assert_eq!(
        app.status_message(),
        None,
        "a changed range clears the status"
    );
    assert_eq!(
        app.export_summary, None,
        "a changed range clears the summary"
    );
    assert!(
        app.undo.is_empty(),
        "a changed range still takes no snapshot"
    );
}

#[test]
fn cycling_the_song_bpm_steps_the_speed_clears_the_preset_and_stops_playback() {
    let (_directory, mut app, id) = app_with_pattern();
    reference_twice(&mut app, id);
    assert_eq!(app.song.as_ref().expect("song").generator.speed, 216);
    assert_eq!(app.song.as_ref().expect("song").generator.preset, Some(0));
    app.toggle_song_transport();
    assert!(app.is_playing());

    let output =
        execute(&mut app, OperationRequest::CycleSongBpm { delta: 1 }).expect("cycle succeeds");

    let song = app.song.as_ref().expect("song");
    assert_eq!(song.generator.speed, 192, "one step down the speed table");
    assert_eq!(
        song.generator.preset, None,
        "manual tempo clears the preset"
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert!(!app.is_playing(), "the running transport stops");
    let OperationOutput::SongBpmCycled {
        previous_speed,
        speed,
        bpm,
        previous_bpm,
    } = &output
    else {
        panic!("expected a bpm result, got {output:?}");
    };
    assert_eq!((*previous_speed, *speed), (216, 192));
    assert_eq!((*previous_bpm, *bpm), (133, 150));
    assert_eq!(output.summary().as_deref(), Some("Set song BPM to 150"));

    let error = execute(&mut app, OperationRequest::CycleSongBpm { delta: 0 })
        .expect_err("a zero cycle refuses");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(app.undo.len(), 1, "the refused cycle took no snapshot");
}
