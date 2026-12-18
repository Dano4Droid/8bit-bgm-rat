//! Whole-candidate counting semantics at the operation seam: one onset rule
//! for all four lanes, hand-computed expectations, the layout-lacks-lane and
//! ADR-0001 freeze precedence cases, and the overridden-row case.

use super::generator_tests::generated_app;
use super::regenerate_freeze_tests::source;
use super::regenerate_slot_tests::{song, source_pattern_mut};
use crate::generator::FreezeToken;
use crate::model::layout::Layout;
use crate::model::note::{DrumKey, LaneNote};
use crate::model::song::RowChoice;
use crate::model::step::{Lane, LaneStep};
use crate::ui::operations::OperationRequest::RegeneratePattern;
use crate::ui::operations::{OperationOutput, OperationRequest, RegenOverrides, execute};

fn regen(
    pattern_id: crate::model::ids::PatternId,
    dry_run: bool,
    overrides: Option<RegenOverrides>,
    freeze: Vec<FreezeToken>,
) -> OperationRequest {
    RegeneratePattern {
        pattern_id,
        keep_seed: false,
        seed: Some(77),
        dry_run,
        overrides,
        freeze,
    }
}

fn candidate(output: &OperationOutput) -> &crate::model::melody::CandidateStats {
    match output {
        OperationOutput::PatternRegenerationPreviewed { candidate, .. }
        | OperationOutput::PatternRegenerated { candidate, .. } => candidate,
        _ => panic!("expected a regeneration result: {output:?}"),
    }
}

/// Hand-set every lane: three melody pitches, holds and a rest; three bass
/// pitches over holds and a rest; two sub pitches over a rest; three drum
/// keys over a hold.
fn hand_set_lanes(app: &mut crate::ui::App, id: crate::model::ids::PatternId) {
    let pattern = source_pattern_mut(app, id);
    let mut melody = [LaneStep::hold(); 16];
    let mut bass = [LaneStep::hold(); 16];
    let mut sub = [LaneStep::hold(); 16];
    let mut drums = [LaneStep::hold(); 16];
    melody[1] = LaneStep::pitch(30);
    melody[5] = LaneStep::pitch(32);
    melody[9] = LaneStep::pitch(30);
    melody[11] = LaneStep {
        note: LaneNote::Rest,
        ..LaneStep::hold()
    };
    bass[0] = LaneStep::pitch(40);
    bass[2] = LaneStep::pitch(40);
    bass[6] = LaneStep {
        note: LaneNote::Rest,
        ..LaneStep::hold()
    };
    bass[8] = LaneStep::pitch(37);
    sub[0] = LaneStep::pitch(20);
    sub[3] = LaneStep::pitch(22);
    sub[12] = LaneStep {
        note: LaneNote::Rest,
        ..LaneStep::hold()
    };
    drums[0] = LaneStep::drum(DrumKey::new(1).unwrap());
    drums[4] = LaneStep::drum(DrumKey::new(3).unwrap());
    drums[8] = LaneStep::drum(DrumKey::new(10).unwrap());
    for (index, step) in pattern.steps.iter_mut().enumerate() {
        let (melody, (bass, (sub, drums))) =
            (melody[index], (bass[index], (sub[index], drums[index])));
        step.melody = melody;
        step.bass = bass;
        step.sub = sub;
        step.drums = drums;
    }
}

#[test]
fn frozen_lanes_count_stored_cells_by_one_rule_across_all_four_lanes() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    hand_set_lanes(&mut app, id);
    let name = song(&app).pattern(id).expect("pattern").name.clone();
    let output = execute(
        &mut app,
        regen(
            id,
            true,
            None,
            vec![
                FreezeToken::Lane(Lane::Melody),
                FreezeToken::Lane(Lane::Bass),
                FreezeToken::Lane(Lane::Sub),
                FreezeToken::Lane(Lane::Drums),
            ],
        ),
    )
    .expect("dry run over frozen lanes");
    let stats = candidate(&output);
    assert_eq!(stats.melody_onsets, 3, "holds and the rest do not count");
    assert_eq!(stats.melody_pitches, vec![30, 32]);
    assert_eq!(stats.bass_onsets, 3, "holds and the rest do not count");
    assert_eq!(stats.sub_onsets, 2, "the rest does not count");
    assert_eq!(stats.drum_onsets, 3, "the hold does not count");
    assert_eq!(
        stats.warnings,
        [format!("pattern {id} ({name}): sparse melody (3 onsets)")]
    );
}

#[test]
fn a_lane_without_stored_cells_counts_zero_even_when_the_layout_lacks_it() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    // No stored sub cells at all, and the override drops sub from the layout:
    // generation writes no sub cells, so the count is 0 either way.
    let output = execute(
        &mut app,
        regen(
            id,
            true,
            Some(RegenOverrides {
                layout: Some(Layout::DRUMS),
                ..RegenOverrides::default()
            }),
            Vec::new(),
        ),
    )
    .expect("dry run without a sub layout");
    let stats = candidate(&output);
    assert_eq!(stats.sub_onsets, 0);
    // Bass id 4's basic row `2.402.402.402.40` has 8 degree cells; all of
    // them resolve to pitches on this progression, none clamps to a rest.
    assert_eq!(stats.bass_onsets, 8);
    // The stored-but-regenerated-away case: stored sub pitches, layout without
    // sub, no freeze. The candidate's sub lane is empty, so the count is 0.
    hand_set_lanes(&mut app, id);
    let output = execute(
        &mut app,
        regen(
            id,
            true,
            Some(RegenOverrides {
                layout: Some(Layout::DRUMS),
                ..RegenOverrides::default()
            }),
            Vec::new(),
        ),
    )
    .expect("dry run dropping sub from the layout");
    assert_eq!(candidate(&output).sub_onsets, 0);
}

#[test]
fn frozen_sub_counts_its_stored_cells_even_when_the_layout_disables_sub() {
    // ADR 0001: frozen lanes are kept verbatim even if a new layout disables
    // them — stored, inert in compile. The count describes exactly that
    // stored candidate, so the frozen cells keep counting.
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    hand_set_lanes(&mut app, id);
    let output = execute(
        &mut app,
        regen(
            id,
            true,
            Some(RegenOverrides {
                layout: Some(Layout::DRUMS),
                ..RegenOverrides::default()
            }),
            vec![FreezeToken::Lane(Lane::Sub)],
        ),
    )
    .expect("dry run freezing sub under a sub-less layout");
    let stats = candidate(&output);
    assert_eq!(stats.sub_onsets, 2, "frozen sub cells count as stored");
    let fresh = execute(
        &mut app,
        regen(
            id,
            false,
            Some(RegenOverrides {
                layout: Some(Layout::DRUMS),
                ..RegenOverrides::default()
            }),
            vec![FreezeToken::Lane(Lane::Sub)],
        ),
    )
    .expect("commit freezing sub under a sub-less layout");
    assert_eq!(
        candidate(&fresh),
        stats,
        "the commit echoes the candidate the preview promised"
    );
    assert_eq!(source(&app, id).layout, Some(Layout::DRUMS));
}

#[test]
fn an_overridden_drums_row_counts_what_commit_writes() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    // Preset 0 regenerates with bass/drums id 4: its final drum row
    // `1000301010003333` carries 8 keys, its basic row `1000301010003013` 7.
    // Drum rows map straight to keys, so the count is seed-independent.
    let overrides = Some(RegenOverrides {
        drums_row: Some(RowChoice::Final),
        ..RegenOverrides::default()
    });
    let preview = execute(&mut app, regen(id, true, overrides, Vec::new()))
        .expect("dry run with the final drum row");
    assert_eq!(candidate(&preview).drum_onsets, 8);

    let overrides = Some(RegenOverrides {
        drums_row: Some(RowChoice::Basic),
        ..RegenOverrides::default()
    });
    let preview = execute(&mut app, regen(id, true, overrides, Vec::new()))
        .expect("dry run with the basic drum row");
    assert_eq!(candidate(&preview).drum_onsets, 7);

    // The same seed commits the counted candidate verbatim.
    let overrides = Some(RegenOverrides {
        drums_row: Some(RowChoice::Final),
        ..RegenOverrides::default()
    });
    let preview = execute(&mut app, regen(id, true, overrides, Vec::new()))
        .expect("preview for the echo check");
    let commit = execute(&mut app, regen(id, false, overrides, Vec::new()))
        .expect("commit for the echo check");
    assert_eq!(candidate(&commit), candidate(&preview));
    assert_eq!(candidate(&commit).drum_onsets, 8);
    assert_eq!(
        candidate(&commit).bass_onsets,
        8,
        "the basic bass row's 8 degree cells all play on this progression"
    );
}

#[test]
fn preview_counts_match_the_committed_steps_the_stats_view_counts() {
    // The preview numbers describe exactly what commit wrote: after the
    // commit, counting the stored steps by the pattern stats view's rule
    // (non-null, non-`-1` notes) agrees with the echoed candidate.
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let preview = execute(&mut app, regen(id, true, None, Vec::new())).expect("dry run at seed 77");
    let commit = execute(&mut app, regen(id, false, None, Vec::new())).expect("commit at seed 77");
    let stats = candidate(&commit);
    assert_eq!(stats, candidate(&preview));
    let stored = source(&app, id);
    let count = |lane: Lane| {
        stored
            .steps
            .iter()
            .filter(|step| {
                matches!(
                    step.lane(lane).note,
                    LaneNote::Pitch(_) | LaneNote::DrumKey(_)
                )
            })
            .count()
    };
    assert_eq!(stats.melody_onsets, count(Lane::Melody));
    assert_eq!(stats.bass_onsets, count(Lane::Bass));
    assert_eq!(stats.sub_onsets, count(Lane::Sub));
    assert_eq!(stats.drum_onsets, count(Lane::Drums));
}
