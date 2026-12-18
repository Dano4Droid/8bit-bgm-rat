//! `regenerate_arrangement_slot` at the operation seam: unique in-place vs
//! shared clone materialization and failure isolation.

use super::generator_tests::generated_app;
use super::regenerate_freeze_tests::{lane_cells, source};
use crate::generator::FreezeToken;
use crate::model::chord::{ChordMask, ChordSpan};
use crate::model::ids::PatternId;
use crate::model::layout::Layout;
use crate::model::note::LaneNote;
use crate::model::song::RowChoice;
use crate::model::step::{Lane, LaneStep, Meter};
use crate::ui::App;
use crate::ui::operations::{OperationOutput, OperationRequest, RegenOverrides, execute};

pub(super) fn slot_regen(
    slot: usize,
    keep_seed: bool,
    seed: Option<u64>,
    dry_run: bool,
    overrides: Option<RegenOverrides>,
    freeze: Vec<FreezeToken>,
) -> OperationRequest {
    OperationRequest::RegenerateArrangementSlot {
        slot,
        keep_seed,
        seed,
        dry_run,
        overrides,
        freeze,
    }
}

pub(super) fn song(app: &App) -> &crate::model::song::Song {
    app.song.as_ref().expect("song")
}

pub(super) fn source_pattern_mut(app: &mut App, id: PatternId) -> &mut crate::model::song::Pattern {
    app.song
        .as_mut()
        .expect("song")
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern")
}

/// One stored melody pitch in step 0, rests with distinct controls elsewhere.
pub(super) fn single_pitch_melody(app: &mut App, id: PatternId, pitch: u8) {
    let pattern = source_pattern_mut(app, id);
    for step in &mut pattern.steps {
        step.melody = LaneStep {
            note: LaneNote::Rest,
            tone: Some(2),
            volume: Some(3),
            gate: Some(4),
        };
    }
    pattern.steps[0].melody = LaneStep {
        note: LaneNote::Pitch(pitch),
        tone: Some(2),
        volume: Some(3),
        gate: Some(4),
    };
}

pub(super) fn span() -> Vec<ChordSpan> {
    vec![ChordSpan {
        loc: 0,
        notes: ChordMask::parse("901093090920").unwrap(),
        base: None,
    }]
}

#[test]
fn unique_reference_slot_regenerates_in_place_with_frozen_cells_and_timing() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let stored_span = span();
    {
        let song = app.song.as_mut().expect("song");
        song.arrangement = vec![id];
        song.playback.play_start = 0;
        song.playback.play_end = 0;
        song.patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .expect("pattern")
            .chord_spans = stored_span.clone();
    }
    single_pitch_melody(&mut app, id, 30);
    {
        let pattern = source_pattern_mut(&mut app, id);
        pattern.steps[3].bass = LaneStep {
            note: LaneNote::Pitch(43),
            tone: Some(7),
            volume: Some(5),
            gate: Some(11),
        };
        pattern.steps[2].speed = Some(200);
        pattern.steps[2].meter = Some(Meter { num: 3, den: 4 });
        pattern.steps[2].step = Some(8);
    }
    let edited = source(&app, id);
    let pool_len = song(&app).patterns.len();
    let before_commit = app.song.clone();
    let entry_count = edited.origin.as_ref().expect("origin").entries.clone();
    app.undo.clear();
    app.dirty = false;
    app.pool_selection = Some(id);
    app.open_tracker_for_selection();
    app.tracker.as_mut().expect("tracker").lanes = vec![Lane::Melody];

    let output = execute(
        &mut app,
        slot_regen(
            0,
            false,
            Some(6),
            false,
            Some(RegenOverrides {
                melo_density: Some(0),
                layout: Some(Layout::SUB_DRUMS),
                ..RegenOverrides::default()
            }),
            vec![FreezeToken::Lane(Lane::Bass), FreezeToken::Timing],
        ),
    )
    .expect("unique slot regenerates in place");
    let OperationOutput::ArrangementSlotRegenerated {
        slot,
        pattern_id,
        source_pattern_id,
        cloned,
        name,
        seed,
        keep_seed,
        ..
    } = output.clone()
    else {
        panic!("expected a slot regeneration result");
    };
    assert_eq!(slot, 0);
    assert_eq!(pattern_id, id);
    assert_eq!(source_pattern_id, id);
    assert!(!cloned);
    assert_eq!(name, edited.name);
    assert_eq!(seed, 6);
    assert!(!keep_seed);
    assert_eq!(
        output.summary(),
        Some(format!(
            "Regenerated pattern \"{}\" at arrangement slot 0",
            edited.name
        ))
    );

    let after = source(&app, id);
    assert_eq!(after.id, id);
    assert_eq!(after.name, edited.name);
    assert_eq!(song(&app).patterns.len(), pool_len, "pool length unchanged");
    assert_eq!(song(&app).arrangement, vec![id], "slot reference unchanged");
    assert_eq!(
        lane_cells(&after, Lane::Bass),
        lane_cells(&edited, Lane::Bass),
        "frozen lane copies stored cells including hand edits and controls"
    );
    assert_eq!(after.steps[2].speed, Some(200));
    assert_eq!(after.steps[2].meter, Some(Meter { num: 3, den: 4 }));
    assert_eq!(after.steps[2].step, Some(8));
    assert_ne!(
        lane_cells(&after, Lane::Melody),
        lane_cells(&edited, Lane::Melody),
        "unfrozen melody regenerates"
    );
    assert_eq!(after.layout, Some(Layout::SUB_DRUMS));
    let origin = after.origin.as_ref().expect("origin");
    assert_eq!(origin.seed, 6);
    assert_eq!(origin.params.layout, Layout::SUB_DRUMS);
    assert_eq!(origin.params.melo_density, 0);
    assert_eq!(origin.entries, entry_count);
    assert_eq!(after.chord_spans, stored_span);

    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert_eq!(app.undo[0], before_commit.expect("song"));
    assert_eq!(
        app.tracker.as_ref().expect("tracker").lanes,
        vec![Lane::Melody, Lane::Bass, Lane::Sub, Lane::Drums],
        "tracker display lanes refresh from the new effective layout"
    );
    let OperationOutput::SongDuration(facts) =
        execute(&mut app, OperationRequest::GetSongDuration).expect("duration read")
    else {
        panic!("expected duration facts");
    };
    assert!(facts.has_timing_overrides, "duration reads stored timing");
}

#[test]
fn shared_reference_slot_appends_variant_and_repoints_only_target_slot() {
    let (directory, mut app, ids) = generated_app();
    let source_id = ids[0];
    let sibling = ids[1];
    let max_id = song(&app)
        .patterns
        .iter()
        .map(|pattern| pattern.id)
        .max()
        .expect("pool");
    let stored_span = span();
    {
        let song = app.song.as_mut().expect("song");
        song.arrangement = vec![source_id, sibling, source_id];
        song.playback.play_start = 0;
        song.playback.play_end = 2;
        song.patterns
            .iter_mut()
            .find(|pattern| pattern.id == source_id)
            .expect("pattern")
            .chord_spans = stored_span.clone();
    }
    single_pitch_melody(&mut app, source_id, 30);
    source_pattern_mut(&mut app, source_id).steps[1].melody = LaneStep {
        note: LaneNote::Rest,
        tone: Some(2),
        volume: Some(6),
        gate: Some(4),
    };
    let edited_source = source(&app, source_id);
    let sibling_before = source(&app, sibling);
    let pool_len = song(&app).patterns.len();
    app.undo.clear();
    app.dirty = false;

    let output = execute(
        &mut app,
        slot_regen(
            2,
            false,
            Some(7),
            false,
            Some(RegenOverrides {
                drums_row: Some(RowChoice::Final),
                layout: Some(Layout::SUB_DRUMS),
                ..RegenOverrides::default()
            }),
            vec![FreezeToken::Channel(1)],
        ),
    )
    .expect("shared slot clones");
    let OperationOutput::ArrangementSlotRegenerated {
        slot,
        pattern_id,
        source_pattern_id,
        cloned,
        name,
        seed,
        candidate,
        ..
    } = output.clone()
    else {
        panic!("expected a slot regeneration result");
    };
    let expected_name = format!("{}*", edited_source.name);
    assert_eq!(slot, 2);
    assert_eq!(source_pattern_id, source_id);
    assert_eq!(pattern_id, max_id + 1, "max existing id + 1");
    assert_eq!(name, expected_name);
    assert!(cloned);
    assert_eq!(seed, 7);
    assert_eq!(
        candidate.warnings,
        [format!(
            "pattern {} ({}): single-pitch melody",
            max_id + 1,
            expected_name
        )]
    );
    assert_eq!(
        output.summary(),
        Some(format!(
            "Regenerated pattern \"{}\" at arrangement slot 2",
            expected_name
        ))
    );

    let after_song = song(&app);
    assert_eq!(
        after_song.arrangement,
        vec![source_id, sibling, pattern_id],
        "only the target slot is repointed"
    );
    assert_eq!(after_song.patterns.len(), pool_len + 1);
    assert_eq!(after_song.patterns.last().expect("appended").id, pattern_id);
    assert_eq!(
        source(&app, source_id),
        edited_source,
        "source pattern stays untouched"
    );
    assert_eq!(source(&app, sibling), sibling_before);
    let fresh = source(&app, pattern_id);
    assert_eq!(
        lane_cells(&fresh, Lane::Melody),
        lane_cells(&edited_source, Lane::Melody),
        "frozen lane copies from the source pattern"
    );
    assert_eq!(fresh.layout, Some(Layout::SUB_DRUMS));
    assert_eq!(fresh.chord_spans, stored_span);
    let origin = fresh.origin.as_ref().expect("origin");
    assert_eq!(origin.seed, 7);
    assert_eq!(origin.params.layout, Layout::SUB_DRUMS);
    let source_origin = edited_source.origin.as_ref().expect("origin");
    assert_eq!(origin.bass_row, source_origin.bass_row);
    assert_eq!(origin.drums_row, RowChoice::Final);
    assert_eq!(origin.entries, source_origin.entries);
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);

    let path = crate::storage::song_path(directory.path(), "slot");
    crate::storage::save_song(&path, after_song).expect("save");
    let loaded = crate::storage::load_song(&path).expect("load");
    assert_eq!(&loaded, after_song, "cloned variant and slot round-trip");
}
