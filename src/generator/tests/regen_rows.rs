//! Stored bass/drums regen rows through single-pattern actions: Generate pattern,
//! Regenerate (both seed rules) and Rebuild accompaniment.

use super::*;
use crate::model::song::Pattern;

/// Library whose `final` rows are unmistakable: every final bass cell is a rest and
/// every final drum cell is a hold, while both `basic` rows stay exactly as built in.
/// Which row was read is therefore observable in the generated lanes alone.
pub(super) fn final_row_library(layout: Layout) -> (Library, GeneratorParams) {
    let mut library = library();
    let params = params(&library, layout);
    for bass in library
        .bass
        .iter_mut()
        .filter(|bass| bass.id == params.bass)
    {
        bass.final_row = [Some(0); 16];
    }
    for drums in library
        .drums
        .iter_mut()
        .filter(|drums| drums.id == params.drums)
    {
        drums.final_row = [None; 16];
    }
    (library, params)
}

pub(super) fn assert_bass_read(steps: &[Step], row: RowChoice) {
    match row {
        RowChoice::Basic => assert!(
            steps
                .iter()
                .any(|step| matches!(step.bass.note, LaneNote::Pitch(_))),
            "basic bass row produces a pitch"
        ),
        RowChoice::Final => assert!(
            steps.iter().all(|step| step.bass.note == LaneNote::Rest),
            "final bass row leaves every step at rest"
        ),
    }
}

pub(super) fn assert_drums_read(steps: &[Step], row: RowChoice) {
    match row {
        RowChoice::Basic => assert!(
            steps
                .iter()
                .any(|step| matches!(step.drums.note, LaneNote::DrumKey(_))),
            "basic drums row produces a hit"
        ),
        RowChoice::Final => assert!(
            steps.iter().all(|step| step.drums.note == LaneNote::Hold),
            "final drums row leaves every step on hold"
        ),
    }
}

pub(super) fn one_bar_pattern(
    library: &Library,
    params: &GeneratorParams,
    layout: Layout,
    seed: u64,
    name: &str,
) -> Pattern {
    let chord = library.chord(0).unwrap();
    let timing = Timing::from(params);
    generate_pattern(
        chord, 0, params, library, layout, seed, timing, timing, name,
    )
    .expect("one-bar generation succeeds")
}

pub(super) fn with_rows(pattern: &Pattern, bass_row: RowChoice, drums_row: RowChoice) -> Pattern {
    let mut stored = pattern.clone();
    let origin = stored.origin.as_mut().unwrap();
    origin.bass_row = bass_row;
    origin.drums_row = drums_row;
    stored
}

fn origin_rows(pattern: &Pattern) -> (RowChoice, RowChoice) {
    let origin = pattern.origin.as_ref().unwrap();
    (origin.bass_row, origin.drums_row)
}

#[test]
fn generate_pattern_records_basic_rows_and_ignores_the_final_start_bars() {
    let (library, mut params) = final_row_library(Layout::SUB_DRUMS);
    // Start bars of 1 would choose `final` for bar 1 under the whole-song rules;
    // one-bar generation has no song-bar context and must not consult them.
    params.bass_final_bar = 1;
    params.drums_final_bar = 1;
    let pattern = one_bar_pattern(&library, &params, Layout::SUB_DRUMS, 5, "New");
    assert_eq!(origin_rows(&pattern), (RowChoice::Basic, RowChoice::Basic));
    // The snapshot still records the settings it was generated under.
    let origin = pattern.origin.as_ref().unwrap();
    assert_eq!(origin.params.bass_final_bar, 1);
    assert_eq!(origin.params.drums_final_bar, 1);
    assert_bass_read(&pattern.steps, RowChoice::Basic);
    assert_drums_read(&pattern.steps, RowChoice::Basic);
}

#[test]
fn regenerate_preserves_each_stored_row_and_actually_reads_it() {
    let (library, params) = final_row_library(Layout::SUB_DRUMS);
    let chord = library.chord(0).unwrap();
    let timing = Timing::from(&params);
    let pattern = one_bar_pattern(&library, &params, Layout::SUB_DRUMS, 5, "Stored");
    // A snapshot of 0/0 would choose `basic` everywhere; the stored rows must win.
    let mut snapshot = params.clone();
    snapshot.bass_final_bar = 0;
    snapshot.drums_final_bar = 0;
    for (bass_row, drums_row) in [
        (RowChoice::Basic, RowChoice::Basic),
        (RowChoice::Final, RowChoice::Basic),
        (RowChoice::Basic, RowChoice::Final),
        (RowChoice::Final, RowChoice::Final),
    ] {
        let stored = with_rows(&pattern, bass_row, drums_row);
        // Both seed rules (same seed and re-roll) go through this seam.
        for seed in [5, 6] {
            let regenerated = regenerate_pattern(&stored, &snapshot, &library, chord, seed, timing)
                .expect("regeneration succeeds");
            assert_eq!(origin_rows(&regenerated), (bass_row, drums_row));
            assert_eq!(regenerated.origin.as_ref().unwrap().seed, seed);
            assert_bass_read(&regenerated.steps, bass_row);
            assert_drums_read(&regenerated.steps, drums_row);
        }
    }
}

#[test]
fn stored_basic_rows_beat_a_snapshot_whose_final_bars_are_one() {
    let (library, params) = final_row_library(Layout::SUB_DRUMS);
    let chord = library.chord(0).unwrap();
    let timing = Timing::from(&params);
    let pattern = one_bar_pattern(&library, &params, Layout::SUB_DRUMS, 7, "AntiDrift");
    let reference = regenerate_pattern(&pattern, &params, &library, chord, 8, timing)
        .expect("default-snapshot regeneration succeeds");
    let mut snapshot = params.clone();
    snapshot.bass_final_bar = 1;
    snapshot.drums_final_bar = 1;
    let regenerated = regenerate_pattern(&pattern, &snapshot, &library, chord, 8, timing)
        .expect("start-bar-1 regeneration succeeds");
    assert_eq!(regenerated.steps, reference.steps);
    assert_eq!(
        origin_rows(&regenerated),
        (RowChoice::Basic, RowChoice::Basic)
    );
    assert_bass_read(&regenerated.steps, RowChoice::Basic);
    assert_drums_read(&regenerated.steps, RowChoice::Basic);

    // The same anti-drift rule binds rebuild: stored basic beats start bars of 1.
    let rebuilt_reference =
        crate::generator::rebuild_accompaniment(&pattern, &params, &library, chord, 9, timing)
            .expect("default-snapshot rebuild succeeds");
    let rebuilt =
        crate::generator::rebuild_accompaniment(&pattern, &snapshot, &library, chord, 9, timing)
            .expect("start-bar-1 rebuild succeeds");
    assert_eq!(rebuilt.steps, rebuilt_reference.steps);
    assert_eq!(origin_rows(&rebuilt), (RowChoice::Basic, RowChoice::Basic));
    assert_bass_read(&rebuilt.steps, RowChoice::Basic);
    assert_drums_read(&rebuilt.steps, RowChoice::Basic);
}

#[test]
fn no_origin_regenerate_and_rebuild_fall_back_to_basic_rows() {
    let (library, mut params) = final_row_library(Layout::SUB_DRUMS);
    params.bass_final_bar = 1;
    params.drums_final_bar = 1;
    let chord = library.chord(0).unwrap();
    let timing = Timing::from(&params);
    let mut pattern = one_bar_pattern(&library, &params, Layout::SUB_DRUMS, 3, "Handmade");
    pattern.origin = None;
    let melody: Vec<_> = pattern.steps.iter().map(|step| step.melody).collect();

    let regenerated = regenerate_pattern(&pattern, &params, &library, chord, 4, timing)
        .expect("no-origin regeneration succeeds");
    assert_eq!(
        origin_rows(&regenerated),
        (RowChoice::Basic, RowChoice::Basic)
    );
    assert_bass_read(&regenerated.steps, RowChoice::Basic);
    assert_drums_read(&regenerated.steps, RowChoice::Basic);

    let rebuilt =
        crate::generator::rebuild_accompaniment(&pattern, &params, &library, chord, 4, timing)
            .expect("no-origin rebuild succeeds");
    assert_eq!(origin_rows(&rebuilt), (RowChoice::Basic, RowChoice::Basic));
    assert_bass_read(&rebuilt.steps, RowChoice::Basic);
    assert_drums_read(&rebuilt.steps, RowChoice::Basic);
    let kept: Vec<_> = rebuilt.steps.iter().map(|step| step.melody).collect();
    assert_eq!(kept, melody);
}

#[test]
fn rebuild_uses_stored_rows_and_keeps_melody_sub_and_reverb_behaviour() {
    let (library, params) = final_row_library(Layout::SUB_DRUMS);
    let chord = library.chord(0).unwrap();
    let timing = Timing::from(&params);
    let pattern = one_bar_pattern(&library, &params, Layout::SUB_DRUMS, 11, "RebuildRows");
    let melody: Vec<_> = pattern.steps.iter().map(|step| step.melody).collect();
    let stored = with_rows(&pattern, RowChoice::Final, RowChoice::Basic);
    // A snapshot of 0/0 would choose `basic` everywhere; the stored rows must win.
    let mut snapshot = params.clone();
    snapshot.bass_final_bar = 0;
    snapshot.drums_final_bar = 0;
    let rebuilt =
        crate::generator::rebuild_accompaniment(&stored, &snapshot, &library, chord, 12, timing)
            .expect("rebuild succeeds");
    let kept: Vec<_> = rebuilt.steps.iter().map(|step| step.melody).collect();
    assert_eq!(kept, melody);
    assert_eq!(origin_rows(&rebuilt), (RowChoice::Final, RowChoice::Basic));
    assert_eq!(rebuilt.origin.as_ref().unwrap().seed, 12);
    assert_bass_read(&rebuilt.steps, RowChoice::Final);
    assert_drums_read(&rebuilt.steps, RowChoice::Basic);
    // Sub is re-rolled from the kept melody, not carried over: erasing the stored
    // sub lane changes nothing about the rebuild.
    let mut erased = stored.clone();
    for step in &mut erased.steps {
        step.sub = crate::model::step::LaneStep::hold();
    }
    let rebuilt_erased =
        crate::generator::rebuild_accompaniment(&erased, &snapshot, &library, chord, 12, timing)
            .expect("rebuild over an erased sub lane succeeds");
    assert_eq!(rebuilt_erased.steps, rebuilt.steps);

    // Reverb still trails the kept melody by one step on a reverb layout.
    let (reverb_library, reverb_params) = final_row_library(Layout::DRUMS_REVERB);
    let reverb_chord = reverb_library.chord(0).unwrap();
    let reverb_timing = Timing::from(&reverb_params);
    let reverb_pattern = one_bar_pattern(
        &reverb_library,
        &reverb_params,
        Layout::DRUMS_REVERB,
        6,
        "ReverbRows",
    );
    let stored_reverb = with_rows(&reverb_pattern, RowChoice::Final, RowChoice::Final);
    let rebuilt_reverb = crate::generator::rebuild_accompaniment(
        &stored_reverb,
        &reverb_params,
        &reverb_library,
        reverb_chord,
        7,
        reverb_timing,
    )
    .expect("reverb rebuild succeeds");
    assert_eq!(
        origin_rows(&rebuilt_reverb),
        (RowChoice::Final, RowChoice::Final)
    );
    assert_bass_read(&rebuilt_reverb.steps, RowChoice::Final);
    assert_drums_read(&rebuilt_reverb.steps, RowChoice::Final);
    for index in 0..PATTERN_STEPS {
        assert_eq!(
            rebuilt_reverb.steps[index].melody,
            reverb_pattern.steps[index].melody
        );
        let previous_melody = reverb_pattern.steps[(index + PATTERN_STEPS - 1) % PATTERN_STEPS]
            .melody
            .note;
        assert_eq!(rebuilt_reverb.steps[index].reverb.note, previous_melody);
    }
}
