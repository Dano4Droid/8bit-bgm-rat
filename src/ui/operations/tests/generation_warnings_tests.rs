//! Generation warnings (ticket 02) at the operation seam: degenerate
//! melody lanes flagged verbatim on generate/regenerate results, in
//! generated order, without disturbing commit, snapshot or summary
//! behaviour.

use super::generator_tests::{empty_pool_app, generated_app};
use crate::model::ids::PatternId;
use crate::model::note::LaneNote;
use crate::ui::operations::{ConfirmFlags, OperationOutput, OperationRequest, execute};

fn crafted_pattern(id: PatternId, name: &str, melody: &[LaneNote]) -> crate::model::song::Pattern {
    use crate::model::step::Step;
    let mut steps: Vec<Step> = (0..16).map(|_| Step::empty()).collect();
    for (step, note) in steps.iter_mut().zip(melody.iter()) {
        step.melody.note = *note;
    }
    crate::model::song::Pattern {
        id,
        name: name.to_owned(),
        chord_spans: Vec::new(),
        layout: None,
        origin: None,
        steps,
    }
}

#[test]
fn melody_warnings_classify_each_degenerate_lane_verbatim() {
    use crate::model::melody::melody_warnings;
    use LaneNote::Pitch as P;
    let empty = crafted_pattern(7, "Lead", &[LaneNote::Hold, LaneNote::Rest]);
    assert_eq!(
        melody_warnings(&[empty]),
        ["pattern 7 (Lead): melody lane empty"]
    );
    let one = crafted_pattern(7, "Lead", &[P(36)]);
    assert_eq!(
        melody_warnings(&[one]),
        ["pattern 7 (Lead): single-pitch melody"]
    );
    let repeated = crafted_pattern(7, "Lead", &[P(36), P(36), P(36)]);
    assert_eq!(
        melody_warnings(&[repeated]),
        ["pattern 7 (Lead): single-pitch melody"],
        "2-3 onsets at one pitch warns single-pitch, not sparse"
    );
    let four_same = crafted_pattern(7, "Lead", &[P(36), P(36), P(36), P(36)]);
    assert_eq!(
        melody_warnings(&[four_same]),
        ["pattern 7 (Lead): single-pitch melody"]
    );
    let sparse_two = crafted_pattern(7, "Lead", &[P(36), P(40)]);
    assert_eq!(
        melody_warnings(&[sparse_two]),
        ["pattern 7 (Lead): sparse melody (2 onsets)"]
    );
    let sparse_three = crafted_pattern(7, "Lead", &[P(36), P(40), P(36)]);
    assert_eq!(
        melody_warnings(&[sparse_three]),
        ["pattern 7 (Lead): sparse melody (3 onsets)"]
    );
    let clean = crafted_pattern(7, "Lead", &[P(36), P(40), P(36), P(41)]);
    assert!(melody_warnings(&[clean]).is_empty());
}

#[test]
fn melody_warnings_follow_pattern_order_and_skip_clean_patterns() {
    use crate::model::melody::melody_warnings;
    use LaneNote::Pitch as P;
    let patterns = vec![
        crafted_pattern(5, "Sparse", &[P(30), P(34)]),
        crafted_pattern(2, "Full", &[P(30), P(34), P(36), P(41)]),
        crafted_pattern(9, "Empty", &[]),
        crafted_pattern(3, "OneNote", &[P(33), P(33)]),
    ];
    assert_eq!(
        melody_warnings(&patterns),
        [
            "pattern 5 (Sparse): sparse melody (2 onsets)",
            "pattern 9 (Empty): melody lane empty",
            "pattern 3 (OneNote): single-pitch melody",
        ]
    );
}

#[test]
fn generate_song_carries_warnings_for_degenerate_patterns_in_order() {
    let (_directory, mut app) = empty_pool_app();
    let mut generator = app.song.as_ref().expect("song").generator.clone();
    generator.seed = 292;
    let output = execute(
        &mut app,
        OperationRequest::GenerateSong {
            generator: Some(generator),
            flags: ConfirmFlags::none(),
        },
    )
    .expect("generate song");
    assert_eq!(output.summary().as_deref(), Some("Generated song"));
    let OperationOutput::SongGenerated {
        patterns, warnings, ..
    } = output
    else {
        panic!("expected generated song");
    };
    assert_eq!(patterns, app.song.as_ref().expect("song").patterns.len());
    assert_eq!(
        warnings,
        [
            "pattern 2 (Pattern 3): single-pitch melody",
            "pattern 5 (Pattern 6): melody lane empty",
        ]
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
}

#[test]
fn regenerate_pattern_warnings_cover_empty_single_and_sparse_lanes() {
    use crate::ui::operations::RegenOverrides;
    // Pinned against the pure generator: density 0 with these origin seeds
    // regenerates 0, 1 and 3 (two-pitch) melody onsets respectively.
    for (origin_seed, tail) in [
        (6_u64, "melody lane empty"),
        (0, "single-pitch melody"),
        (1, "sparse melody (3 onsets)"),
    ] {
        let (_directory, mut app, ids) = generated_app();
        let id = ids[0];
        let (name, lowest) = {
            let song = app.song.as_mut().expect("song");
            let pattern = song
                .patterns
                .iter_mut()
                .find(|p| p.id == id)
                .expect("pattern");
            let origin = pattern.origin.as_mut().expect("origin");
            origin.seed = origin_seed;
            (pattern.name.clone(), origin.params.melo_lowest_note)
        };
        app.undo.clear();
        app.dirty = false;
        let output = execute(
            &mut app,
            OperationRequest::RegeneratePattern {
                pattern_id: id,
                keep_seed: true,
                seed: None,
                dry_run: false,
                overrides: Some(RegenOverrides {
                    melo_density: Some(0),
                    melo_use16: Some(false),
                    melo_lowest_note: Some(lowest),
                    ..RegenOverrides::default()
                }),
                freeze: Vec::new(),
            },
        )
        .expect("regenerate through operation");
        let expected_summary = format!("Regenerated pattern \"{name}\"");
        assert_eq!(output.summary().as_deref(), Some(expected_summary.as_str()));
        let OperationOutput::PatternRegenerated { candidate, .. } = output else {
            panic!("expected regenerated pattern");
        };
        assert_eq!(
            candidate.warnings,
            [format!("pattern {id} ({name}): {tail}")]
        );
        assert_eq!(app.undo.len(), 1);
        assert!(app.dirty);
    }
}

#[test]
fn regenerate_clean_pattern_yields_no_warnings_despite_degenerate_siblings() {
    let (_directory, mut app, ids) = generated_app();
    let (target, sibling) = (ids[0], ids[1]);
    {
        let song = app.song.as_mut().expect("song");
        let sibling_pattern = song
            .patterns
            .iter_mut()
            .find(|p| p.id == sibling)
            .expect("sibling");
        for step in &mut sibling_pattern.steps {
            step.melody.note = LaneNote::Rest;
        }
    }
    app.undo.clear();
    app.dirty = false;
    let output = execute(
        &mut app,
        OperationRequest::RegeneratePattern {
            pattern_id: target,
            keep_seed: true,
            seed: None,
            dry_run: false,
            overrides: None,
            freeze: Vec::new(),
        },
    )
    .expect("regenerate clean pattern");
    let OperationOutput::PatternRegenerated { candidate, .. } = output else {
        panic!("expected regenerated pattern");
    };
    assert!(
        candidate.warnings.is_empty(),
        "clean regeneration warns about nothing: {:?}",
        candidate.warnings
    );
    let song = app.song.as_ref().expect("song");
    let sibling_pattern = song.pattern(sibling).expect("sibling");
    assert!(
        sibling_pattern
            .steps
            .iter()
            .all(|step| step.melody.note == LaneNote::Rest)
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
}
