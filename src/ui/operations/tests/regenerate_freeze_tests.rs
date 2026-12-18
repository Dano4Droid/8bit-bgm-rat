//! Freeze selectors and post-freeze result semantics for `regenerate_pattern`
//! at the operation seam: complete lane cells, timing, melody input,
//! channel resolution from source display lanes, and duplicate rejection.

use super::generator_tests::generated_app;
use crate::generator::FreezeToken;
use crate::model::ids::PatternId;
use crate::model::layout::Layout;
use crate::model::note::{DrumKey, LaneNote};
use crate::model::song::{Pattern, Song};
use crate::model::step::{Lane, LaneStep, Meter};
use crate::ui::App;
use crate::ui::operations::{OperationRequest, RegenOverrides, execute};

pub(super) fn regen(
    pattern_id: PatternId,
    dry_run: bool,
    seed: Option<u64>,
    overrides: Option<RegenOverrides>,
    freeze: Vec<FreezeToken>,
) -> OperationRequest {
    OperationRequest::RegeneratePattern {
        pattern_id,
        keep_seed: false,
        seed,
        dry_run,
        overrides,
        freeze,
    }
}

pub(super) fn source(app: &App, id: PatternId) -> Pattern {
    app.song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern")
        .clone()
}

pub(super) fn restore(app: &mut App, base: &Song) {
    app.song = Some(base.clone());
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
}

pub(super) fn lane_cells(pattern: &Pattern, lane: Lane) -> Vec<LaneStep> {
    pattern.steps.iter().map(|step| *step.lane(lane)).collect()
}

pub(super) fn sentinel(app: &mut App, id: PatternId, layout: Option<Layout>) -> Pattern {
    let drum = DrumKey::new(1).unwrap();
    let song = app.song.as_mut().expect("song");
    let pattern = song
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern");
    pattern.layout = layout;
    for step in &mut pattern.steps {
        step.melody = LaneStep {
            note: LaneNote::Pitch(1),
            tone: Some(1),
            volume: Some(1),
            gate: Some(1),
        };
        step.bass = LaneStep {
            note: LaneNote::Rest,
            tone: Some(2),
            volume: Some(2),
            gate: Some(2),
        };
        step.sub = LaneStep {
            note: LaneNote::Pitch(1),
            tone: Some(3),
            volume: Some(3),
            gate: Some(3),
        };
        step.drums = LaneStep {
            note: LaneNote::DrumKey(drum),
            tone: Some(4),
            volume: Some(4),
            gate: Some(4),
        };
        step.reverb = LaneStep {
            note: LaneNote::Pitch(1),
            tone: Some(5),
            volume: Some(5),
            gate: Some(5),
        };
    }
    pattern.clone()
}

#[test]
fn frozen_lanes_by_name_and_channel_copy_complete_cells_and_regenerate_the_rest() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let base = {
        sentinel(&mut app, id, Some(Layout::SUB_DRUMS));
        app.song.as_ref().expect("song").clone()
    };
    let source_pattern = source(&app, id);
    let cases = [
        (Lane::Melody, 1),
        (Lane::Bass, 2),
        (Lane::Sub, 3),
        (Lane::Drums, 4),
    ];
    for (lane, channel) in cases {
        restore(&mut app, &base);
        execute(
            &mut app,
            regen(id, false, Some(6), None, vec![FreezeToken::Lane(lane)]),
        )
        .expect("freeze by lane name");
        let by_name = source(&app, id);
        assert_eq!(
            lane_cells(&by_name, lane),
            lane_cells(&source_pattern, lane),
            "{lane:?} cells copy verbatim including controls"
        );
        for other in Lane::ALL {
            if other != lane {
                assert_ne!(
                    lane_cells(&by_name, other),
                    lane_cells(&source_pattern, other),
                    "{other:?} regenerates when only {lane:?} is frozen"
                );
            }
        }

        restore(&mut app, &base);
        execute(
            &mut app,
            regen(
                id,
                false,
                Some(6),
                None,
                vec![FreezeToken::Channel(channel)],
            ),
        )
        .expect("freeze by channel");
        assert_eq!(
            source(&app, id),
            by_name,
            "channel {channel} is equivalent to the {lane:?} lane name"
        );
    }
}

#[test]
fn reverb_channel_four_resolves_from_the_source_display_lanes() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    sentinel(&mut app, id, Some(Layout::DRUMS_REVERB));
    let source_pattern = source(&app, id);
    execute(
        &mut app,
        regen(id, false, Some(6), None, vec![FreezeToken::Channel(4)]),
    )
    .expect("freeze reverb channel");
    let result = source(&app, id);
    assert_eq!(
        lane_cells(&result, Lane::Reverb),
        lane_cells(&source_pattern, Lane::Reverb)
    );
    assert_ne!(
        lane_cells(&result, Lane::Sub),
        lane_cells(&source_pattern, Lane::Sub)
    );
}

#[test]
fn frozen_timing_copies_stored_tempo_fields_while_unfrozen_timing_uses_effective_params() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let base = {
        let song = app.song.as_mut().expect("song");
        let pattern = song
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .expect("pattern");
        let origin = pattern.origin.as_mut().expect("origin");
        origin.params.speed = 192;
        origin.params.meter = Meter { num: 3, den: 4 };
        origin.params.step = 8;
        pattern.steps[0].speed = Some(200);
        pattern.steps[0].meter = Some(Meter { num: 3, den: 4 });
        pattern.steps[0].step = Some(8);
        pattern.steps[7].speed = Some(150);
        pattern.steps[7].meter = Some(Meter { num: 5, den: 8 });
        pattern.steps[7].step = Some(4);
        song.clone()
    };
    let timing = |pattern: &Pattern| -> Vec<(Option<u16>, Option<Meter>, Option<u8>)> {
        pattern
            .steps
            .iter()
            .map(|step| (step.speed, step.meter, step.step))
            .collect()
    };
    let source_timing = timing(&source(&app, id));

    execute(
        &mut app,
        regen(id, false, None, None, vec![FreezeToken::Timing]),
    )
    .expect("frozen timing commits");
    assert_eq!(timing(&source(&app, id)), source_timing);

    restore(&mut app, &base);
    execute(&mut app, regen(id, false, None, None, Vec::new())).expect("unfrozen timing commits");
    let generated = source(&app, id);
    assert_eq!(
        (
            generated.steps[0].speed,
            generated.steps[0].meter,
            generated.steps[0].step
        ),
        (Some(192), Some(Meter { num: 3, den: 4 }), Some(8))
    );
    for (index, step) in generated.steps.iter().enumerate().skip(1) {
        assert_eq!(
            (step.speed, step.meter, step.step),
            (None, None, None),
            "step {index}"
        );
    }
    assert_ne!(timing(&generated), source_timing);
}

fn melody_variant(source: &Pattern, pitches: &[(usize, u8)]) -> Pattern {
    let mut pattern = source.clone();
    for step in &mut pattern.steps {
        step.melody = LaneStep {
            note: LaneNote::Rest,
            tone: Some(2),
            volume: Some(3),
            gate: Some(4),
        };
    }
    for &(index, pitch) in pitches {
        pattern.steps[index].melody = LaneStep {
            note: LaneNote::Pitch(pitch),
            tone: Some(2),
            volume: Some(3),
            gate: Some(4),
        };
    }
    pattern
}

#[test]
fn frozen_melody_by_name_and_channel_one_feeds_regenerated_sub_and_reverb() {
    // Sub follows the frozen melody input.
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    sentinel(&mut app, id, Some(Layout::SUB_DRUMS));
    let base_pattern = source(&app, id);
    let melody_a = melody_variant(&base_pattern, &[(0, 36), (4, 40), (8, 36), (12, 43)]);
    let melody_b = melody_variant(&base_pattern, &[(0, 31), (8, 35), (12, 31)]);

    let mut base = app.song.as_ref().expect("song").clone();
    base.patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern")
        .clone_from(&melody_a);
    restore(&mut app, &base);
    execute(
        &mut app,
        regen(
            id,
            false,
            Some(6),
            None,
            vec![FreezeToken::Lane(Lane::Melody)],
        ),
    )
    .expect("frozen melody by name");
    let result_a = source(&app, id);
    assert_eq!(
        lane_cells(&result_a, Lane::Melody),
        lane_cells(&melody_a, Lane::Melody)
    );
    assert_ne!(
        lane_cells(&result_a, Lane::Sub),
        lane_cells(&base_pattern, Lane::Sub),
        "sub regenerates rather than keeping sentinel cells"
    );

    base.patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern")
        .clone_from(&melody_b);
    restore(&mut app, &base);
    execute(
        &mut app,
        regen(id, false, Some(6), None, vec![FreezeToken::Channel(1)]),
    )
    .expect("frozen melody by channel 1");
    let result_b = source(&app, id);
    assert_eq!(
        lane_cells(&result_b, Lane::Melody),
        lane_cells(&melody_b, Lane::Melody)
    );
    assert_ne!(
        lane_cells(&result_a, Lane::Sub),
        lane_cells(&result_b, Lane::Sub),
        "regenerated sub follows the frozen melody input"
    );

    // Reverb trails the frozen melody too.
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    sentinel(&mut app, id, Some(Layout::DRUMS_REVERB));
    let base_pattern = source(&app, id);
    let melody_a = melody_variant(&base_pattern, &[(0, 36), (4, 40), (8, 36), (12, 43)]);
    let melody_b = melody_variant(&base_pattern, &[(0, 31), (8, 35), (12, 31)]);
    let mut base = app.song.as_ref().expect("song").clone();
    base.patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern")
        .clone_from(&melody_a);
    restore(&mut app, &base);
    execute(
        &mut app,
        regen(id, false, Some(6), None, vec![FreezeToken::Channel(1)]),
    )
    .expect("frozen melody regenerates reverb");
    let result_a = source(&app, id);
    assert_eq!(
        lane_cells(&result_a, Lane::Melody),
        lane_cells(&melody_a, Lane::Melody)
    );
    assert_ne!(
        lane_cells(&result_a, Lane::Reverb),
        lane_cells(&base_pattern, Lane::Reverb)
    );
    base.patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern")
        .clone_from(&melody_b);
    restore(&mut app, &base);
    execute(
        &mut app,
        regen(
            id,
            false,
            Some(6),
            None,
            vec![FreezeToken::Lane(Lane::Melody)],
        ),
    )
    .expect("other frozen melody regenerates reverb");
    let result_b = source(&app, id);
    assert_ne!(
        lane_cells(&result_a, Lane::Reverb),
        lane_cells(&result_b, Lane::Reverb),
        "regenerated reverb follows the frozen melody input"
    );
}

#[test]
fn freezing_melody_or_channel_one_without_stored_pitches_rejects_like_rebuild() {
    for token in [FreezeToken::Lane(Lane::Melody), FreezeToken::Channel(1)] {
        let (_directory, mut app, ids) = generated_app();
        let id = ids[0];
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
        }
        let before = app.song.clone();
        let error = execute(&mut app, regen(id, false, None, None, vec![token]))
            .expect_err("no melody rejects");
        assert_eq!(error.code(), "validation_failed");
        assert!(error.message().contains("no melody"), "{}", error.message());
        assert_eq!(app.song, before);
        assert!(app.undo.is_empty() && !app.dirty);
    }
}
