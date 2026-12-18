//! Freeze channel resolution against the source display lanes, duplicate
//! rejection after resolution, and post-freeze dry-run candidate parity.

use super::generator_tests::generated_app;
use super::regenerate_freeze_tests::{lane_cells, regen, restore, sentinel, source};
use crate::generator::FreezeToken;
use crate::model::layout::Layout;
use crate::model::step::{Lane, LaneStep};
use crate::ui::operations::{RegenOverrides, execute};

#[test]
fn channel_resolution_uses_source_layout_and_keeps_disabled_frozen_lanes_stored() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let base = {
        sentinel(&mut app, id, Some(Layout::DRUMS));
        app.song.as_ref().expect("song").clone()
    };
    let source_pattern = source(&app, id);
    // DRUMS displays melody, bass, drums, sub: column 4 is sub even when the
    // override switches to SUB_DRUMS where column 4 would be drums.
    execute(
        &mut app,
        regen(
            id,
            false,
            Some(6),
            Some(RegenOverrides {
                layout: Some(Layout::SUB_DRUMS),
                ..RegenOverrides::default()
            }),
            vec![FreezeToken::Channel(4)],
        ),
    )
    .expect("source-layout channel resolution");
    let result = source(&app, id);
    assert_eq!(result.layout, Some(Layout::SUB_DRUMS));
    assert_eq!(
        result.origin.as_ref().expect("origin").params.layout,
        Layout::SUB_DRUMS
    );
    assert_eq!(
        lane_cells(&result, Lane::Sub),
        lane_cells(&source_pattern, Lane::Sub),
        "source column 4 was sub"
    );
    assert_ne!(
        lane_cells(&result, Lane::Drums),
        lane_cells(&source_pattern, Lane::Drums),
        "drums regenerate instead of freezing as the override column would"
    );

    // An inactive source lane selected by channel still freezes stored cells.
    restore(&mut app, &base);
    sentinel(&mut app, id, Some(Layout::NONE));
    let source_none = source(&app, id);
    execute(
        &mut app,
        regen(id, false, Some(6), None, vec![FreezeToken::Channel(3)]),
    )
    .expect("inactive displayed lane freezes");
    let result = source(&app, id);
    assert_eq!(result.layout, Some(Layout::NONE));
    assert_eq!(
        lane_cells(&result, Lane::Sub),
        lane_cells(&source_none, Lane::Sub)
    );
    assert_ne!(
        lane_cells(&result, Lane::Drums),
        lane_cells(&source_none, Lane::Drums)
    );

    // A frozen lane stays stored even when the new layout disables it.
    restore(&mut app, &base);
    sentinel(&mut app, id, Some(Layout::SUB_DRUMS));
    let source_sub = source(&app, id);
    execute(
        &mut app,
        regen(
            id,
            false,
            Some(6),
            Some(RegenOverrides {
                layout: Some(Layout::NONE),
                ..RegenOverrides::default()
            }),
            vec![FreezeToken::Lane(Lane::Sub)],
        ),
    )
    .expect("disabled frozen lane stays stored");
    let result = source(&app, id);
    assert_eq!(result.layout, Some(Layout::NONE));
    assert_eq!(
        result.origin.as_ref().expect("origin").params.layout,
        Layout::NONE
    );
    assert_eq!(
        lane_cells(&result, Lane::Sub),
        lane_cells(&source_sub, Lane::Sub)
    );
}

#[test]
fn duplicate_freeze_selections_after_channel_resolution_reject_naming_freeze() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    sentinel(&mut app, id, Some(Layout::SUB_DRUMS));
    let base = app.song.as_ref().expect("song").clone();
    let duplicates = [
        vec![
            FreezeToken::Lane(Lane::Melody),
            FreezeToken::Lane(Lane::Melody),
        ],
        vec![FreezeToken::Channel(1), FreezeToken::Channel(1)],
        vec![FreezeToken::Lane(Lane::Melody), FreezeToken::Channel(1)],
        vec![FreezeToken::Channel(1), FreezeToken::Lane(Lane::Melody)],
        vec![FreezeToken::Lane(Lane::Bass), FreezeToken::Channel(2)],
        vec![FreezeToken::Lane(Lane::Sub), FreezeToken::Channel(3)],
        vec![FreezeToken::Channel(3), FreezeToken::Lane(Lane::Sub)],
        vec![FreezeToken::Lane(Lane::Drums), FreezeToken::Channel(4)],
        vec![FreezeToken::Timing, FreezeToken::Timing],
    ];
    for freeze in duplicates {
        restore(&mut app, &base);
        let before = app.song.clone();
        let error = execute(&mut app, regen(id, false, Some(6), None, freeze))
            .expect_err("duplicate freeze rejected");
        assert_eq!(error.code(), "validation_failed");
        assert!(error.message().contains("freeze"), "{}", error.message());
        assert_eq!(app.song, before);
        assert!(app.undo.is_empty() && !app.dirty);
    }
}

#[test]
fn dry_run_after_freeze_reports_final_candidate_stats_and_matches_commit() {
    use crate::ui::operations::OperationOutput;
    use crate::ui::playback::PlaybackKind;
    use crate::ui::strip::{StepNote, StepView};

    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let name = source(&app, id).name;
    {
        let pattern = app
            .song
            .as_mut()
            .expect("song")
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .expect("pattern");
        for step in &mut pattern.steps {
            step.melody = LaneStep::hold();
        }
        pattern.steps[1].melody = LaneStep::pitch(30);
        pattern.steps[5].melody = LaneStep::pitch(32);
        pattern.steps[9].melody = LaneStep::pitch(30);
    }
    let before = app.song.clone();
    app.playing = PlaybackKind::Song;
    app.markers.update(Some(&StepView {
        slot: 0,
        step: 0,
        lanes: vec![(Lane::Bass, StepNote::Pitch(36))],
    }));
    let markers_before = app.markers.clone();
    let freeze = vec![FreezeToken::Channel(1)];
    let overrides = Some(RegenOverrides {
        melo_density: Some(4),
        ..RegenOverrides::default()
    });
    let preview = execute(
        &mut app,
        regen(id, true, Some(77), overrides, freeze.clone()),
    )
    .expect("dry run with frozen melody");
    let OperationOutput::PatternRegenerationPreviewed {
        pattern_id,
        name: preview_name,
        seed,
        candidate: preview_candidate,
    } = preview
    else {
        panic!("expected preview");
    };
    assert_eq!(pattern_id, id);
    assert_eq!(preview_name, name);
    assert_eq!(seed, 77);
    assert_eq!(
        preview_candidate.melody_onsets, 3,
        "statistics use the frozen melody"
    );
    assert_eq!(preview_candidate.melody_pitches, vec![30, 32]);
    let expected_warning = format!("pattern {id} ({name}): sparse melody (3 onsets)");
    assert_eq!(preview_candidate.warnings, [expected_warning.clone()]);
    assert_eq!(app.song, before, "dry run leaves the live song untouched");
    assert!(app.undo.is_empty() && !app.dirty);
    assert_eq!(app.playing, PlaybackKind::Song);
    assert_eq!(app.markers, markers_before);

    let commit = execute(&mut app, regen(id, false, Some(77), overrides, freeze))
        .expect("commit with frozen melody");
    let OperationOutput::PatternRegenerated {
        pattern_id,
        seed,
        candidate: commit_candidate,
        ..
    } = commit
    else {
        panic!("expected commit");
    };
    assert_eq!(pattern_id, id);
    assert_eq!(seed, 77);
    assert_eq!(commit_candidate.warnings, [expected_warning]);
    assert_eq!(
        commit_candidate, preview_candidate,
        "the commit echoes the candidate the preview promised"
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    let committed = source(&app, id);
    let cloned_melody: Vec<LaneStep> = before
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern")
        .steps
        .iter()
        .map(|step| step.melody)
        .collect();
    assert_eq!(
        committed
            .steps
            .iter()
            .map(|step| step.melody)
            .collect::<Vec<_>>(),
        cloned_melody
    );
    assert_eq!(
        committed.origin.as_ref().expect("origin").seed,
        77,
        "effective seed stored in origin"
    );
}
