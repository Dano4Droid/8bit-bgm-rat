use super::generator_tests::generated_app;
use super::regenerate_preview_tests::regenerate;
use crate::model::ids::PatternId;
use crate::model::note::LaneNote;
use crate::ui::App;
use crate::ui::operations::{OperationOutput, RegenOverrides, execute};

fn melody_stats(pattern: &crate::model::song::Pattern) -> (usize, Vec<u8>) {
    let mut onsets = 0;
    let mut pitches = Vec::new();
    for step in &pattern.steps {
        if let LaneNote::Pitch(pitch) = step.melody.note {
            onsets += 1;
            pitches.push(pitch);
        }
    }
    pitches.sort_unstable();
    pitches.dedup();
    (onsets, pitches)
}

struct PreviewRoundTrip {
    preview: (u64, usize, Vec<u8>, Vec<String>),
    candidate: crate::model::melody::CandidateStats,
    commit: (u64, u64),
    committed_stats: (usize, Vec<u8>),
}

fn preview_then_commit(
    app: &mut App,
    id: PatternId,
    seed: u64,
    overrides: Option<RegenOverrides>,
) -> PreviewRoundTrip {
    let preview = execute(app, regenerate(id, false, Some(seed), true, overrides))
        .expect("preview with explicit seed and overrides");
    let OperationOutput::PatternRegenerationPreviewed {
        seed: preview_seed,
        candidate,
        ..
    } = preview
    else {
        panic!("expected a dry-run preview");
    };
    let commit = execute(app, regenerate(id, false, Some(seed), false, overrides))
        .expect("commit with the same seed and overrides");
    let OperationOutput::PatternRegenerated {
        seed: commit_seed,
        candidate: commit_candidate,
        ..
    } = commit
    else {
        panic!("expected a committed regeneration");
    };
    let committed = app
        .song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern");
    PreviewRoundTrip {
        preview: (
            preview_seed,
            candidate.melody_onsets,
            candidate.melody_pitches.clone(),
            candidate.warnings.clone(),
        ),
        candidate: commit_candidate.clone(),
        commit: (
            commit_seed,
            committed.origin.as_ref().expect("origin").seed,
        ),
        committed_stats: melody_stats(committed),
    }
}

#[test]
fn dry_run_candidate_equals_the_commit_for_explicit_seed_and_overrides() {
    // Degenerate candidate: empty melody lane.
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
    let round_trip = preview_then_commit(
        &mut app,
        id,
        6,
        Some(RegenOverrides {
            melo_density: Some(0),
            melo_use16: Some(false),
            melo_lowest_note: Some(28),
            ..RegenOverrides::default()
        }),
    );
    let (preview_seed, preview_onsets, preview_pitches, preview_warnings) = round_trip.preview;
    let (commit_seed, origin_seed) = round_trip.commit;
    assert_eq!(preview_seed, 6);
    assert_eq!(preview_onsets, 0);
    assert!(preview_pitches.is_empty());
    assert_eq!(
        preview_warnings,
        [format!("pattern {id} ({name}): melody lane empty")]
    );
    assert_eq!(commit_seed, preview_seed);
    assert_eq!(origin_seed, 6);
    assert_eq!(
        round_trip.candidate.warnings, preview_warnings,
        "the commit echoes the candidate the preview promised"
    );
    assert_eq!(round_trip.committed_stats, (0, Vec::new()));

    // Healthy 4+ onset melody whose onsets all land in steps 0..=4: no
    // concentrated-onsets warning on either side.
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let round_trip = preview_then_commit(
        &mut app,
        id,
        238,
        Some(RegenOverrides {
            melo_density: Some(2),
            melo_use16: Some(true),
            melo_lowest_note: Some(28),
            ..RegenOverrides::default()
        }),
    );
    let (preview_seed, preview_onsets, preview_pitches, preview_warnings) = round_trip.preview;
    let (commit_seed, origin_seed) = round_trip.commit;
    assert_eq!(preview_seed, 238);
    assert_eq!(preview_onsets, 4);
    assert_eq!(preview_pitches, [28, 29]);
    assert!(
        preview_warnings.is_empty(),
        "healthy all-early melody has no candidate warning: {preview_warnings:?}"
    );
    assert_eq!(commit_seed, preview_seed);
    assert_eq!(origin_seed, 238);
    assert_eq!(
        round_trip.candidate.warnings, preview_warnings,
        "the commit echoes the candidate the preview promised"
    );
    assert_eq!(
        round_trip.committed_stats,
        (preview_onsets, preview_pitches)
    );
}

#[test]
fn dry_run_and_commit_refuse_identically_without_changing_anything() {
    // Unknown pattern.
    let (_directory, mut app, _ids) = generated_app();
    let before = app.song.clone();
    let dry = execute(&mut app, regenerate(999_999, false, None, true, None))
        .expect_err("dry run unknown pattern");
    let commit = execute(&mut app, regenerate(999_999, false, None, false, None))
        .expect_err("commit unknown pattern");
    assert_eq!(dry.code(), "not_found");
    assert_eq!(
        (dry.code(), dry.message()),
        (commit.code(), commit.message())
    );
    assert_eq!(app.song, before);
    assert!(app.undo.is_empty() && !app.dirty);

    // Missing chord progression.
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    app.song.as_mut().expect("song").generator.chord = 999_999;
    let before = app.song.clone();
    let dry = execute(&mut app, regenerate(id, false, None, true, None))
        .expect_err("dry run missing chord");
    let commit = execute(&mut app, regenerate(id, false, None, false, None))
        .expect_err("commit missing chord");
    assert_eq!(dry.code(), "validation_failed");
    assert_eq!(
        (dry.code(), dry.message()),
        (commit.code(), commit.message())
    );
    assert_eq!(app.song, before);
    assert!(app.undo.is_empty() && !app.dirty);

    // Invalid overridden params.
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let before = app.song.clone();
    let bad = Some(RegenOverrides {
        melo_density: Some(7),
        melo_use16: Some(true),
        melo_lowest_note: Some(28),
        ..RegenOverrides::default()
    });
    let dry = execute(&mut app, regenerate(id, false, None, true, bad))
        .expect_err("dry run invalid params");
    let commit = execute(&mut app, regenerate(id, false, None, false, bad))
        .expect_err("commit invalid params");
    assert_eq!(dry.code(), "validation_failed");
    assert_eq!(
        (dry.code(), dry.message()),
        (commit.code(), commit.message())
    );
    assert_eq!(app.song, before);
    assert!(app.undo.is_empty() && !app.dirty);
}
