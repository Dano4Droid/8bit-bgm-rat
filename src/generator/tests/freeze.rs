//! Freeze selection and post-generation freeze merge rules at the generator seam.

use super::regen_rows::one_bar_pattern;
use super::*;
use crate::generator::{
    FreezeError, FreezeSet, FreezeToken, RegenerationInput, freeze_for_pattern, freeze_from_value,
    parse_freeze_value, regenerate_bar, resolve_freeze,
};
use crate::model::chord::Chord;
use crate::model::library::Library;
use crate::model::note::DrumKey;
use crate::model::song::Pattern;
use crate::model::step::{Lane, LaneStep};
use serde_json::json;

const DEFAULTS: Timing = Timing {
    speed: 216,
    meter: Meter { num: 4, den: 4 },
    step: 16,
};

pub(super) fn run_all(
    pattern: &Pattern,
    params: &GeneratorParams,
    library: &Library,
    chord: &Chord,
    seed: u64,
    freeze: FreezeSet,
    layout: Option<Layout>,
) -> Result<Pattern, GeneratorError> {
    let defaults = DEFAULTS;
    regenerate_bar(&RegenerationInput {
        pattern,
        params,
        rows: None,
        layout,
        library,
        song_chord: chord,
        seed,
        defaults,
        freeze,
        params_context: "origin.params",
    })
}

pub(super) fn run(
    pattern: &Pattern,
    params: &GeneratorParams,
    library: &Library,
    chord: &Chord,
    seed: u64,
    freeze: FreezeSet,
) -> Result<Pattern, GeneratorError> {
    run_all(pattern, params, library, chord, seed, freeze, None)
}

pub(super) fn one_lane(lane: Lane) -> FreezeSet {
    let mut set = FreezeSet::default();
    match lane {
        Lane::Melody => set.melody = true,
        Lane::Bass => set.bass = true,
        Lane::Sub => set.sub = true,
        Lane::Drums => set.drums = true,
        Lane::Reverb => set.reverb = true,
    }
    set
}

pub(super) fn lane_cells(pattern: &Pattern, lane: Lane) -> Vec<LaneStep> {
    pattern.steps.iter().map(|step| *step.lane(lane)).collect()
}

pub(super) fn sentinel_source(
    library: &Library,
    params: &GeneratorParams,
    layout: Layout,
) -> Pattern {
    let mut source = one_bar_pattern(library, params, layout, 5, "Freeze");
    let drum = DrumKey::new(1).unwrap();
    for step in &mut source.steps {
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
    source
}

#[test]
fn freeze_accepts_names_channels_mixed_and_absent_null_empty() {
    for value in [None, Some(&json!(null)), Some(&json!([]))] {
        assert_eq!(
            freeze_from_value(value, Layout::SUB_DRUMS).unwrap(),
            FreezeSet::default()
        );
    }
    let mixed = freeze_from_value(
        Some(&json!(["melody", 2, 3, "timing"])),
        Layout::DRUMS_REVERB,
    )
    .expect("mixed selectors parse");
    assert_eq!(
        mixed,
        FreezeSet {
            melody: true,
            bass: true,
            drums: true,
            timing: true,
            ..FreezeSet::default()
        }
    );
    let mixed = freeze_from_value(Some(&json!(["bass", 3])), Layout::SUB)
        .expect("lane name and channel mix");
    assert_eq!(
        mixed,
        FreezeSet {
            bass: true,
            sub: true,
            ..FreezeSet::default()
        }
    );
}

#[test]
fn channels_resolve_through_the_source_layout_display_lane_order() {
    for layout in [
        Layout::NONE,
        Layout::REVERB,
        Layout::DRUMS,
        Layout::SUB,
        Layout::SUB_DRUMS,
        Layout::DRUMS_REVERB,
    ] {
        assert_eq!(
            resolve_freeze(&[FreezeToken::Channel(1)], layout).unwrap(),
            one_lane(Lane::Melody)
        );
        assert_eq!(
            resolve_freeze(&[FreezeToken::Channel(2)], layout).unwrap(),
            one_lane(Lane::Bass)
        );
    }
    let columns = [
        (Layout::NONE, Lane::Sub, Lane::Drums),
        (Layout::REVERB, Lane::Reverb, Lane::Sub),
        (Layout::DRUMS, Lane::Drums, Lane::Sub),
        (Layout::SUB, Lane::Sub, Lane::Drums),
        (Layout::SUB_DRUMS, Lane::Sub, Lane::Drums),
        (Layout::DRUMS_REVERB, Lane::Drums, Lane::Reverb),
    ];
    for (layout, third, fourth) in columns {
        assert_eq!(
            resolve_freeze(&[FreezeToken::Channel(3)], layout).unwrap(),
            one_lane(third),
            "{layout:?} column 3"
        );
        assert_eq!(
            resolve_freeze(&[FreezeToken::Channel(4)], layout).unwrap(),
            one_lane(fourth),
            "{layout:?} column 4"
        );
    }
}

#[test]
fn freeze_for_pattern_uses_pattern_layout_then_generator_layout() {
    let library = library();
    let params = params(&library, Layout::DRUMS);
    let mut source = one_bar_pattern(&library, &params, Layout::DRUMS, 5, "Channels");
    source.layout = None;
    source.origin.as_mut().unwrap().params.layout = Layout::DRUMS;

    let resolved = freeze_for_pattern(Some(&json!([3])), &source, Layout::SUB).unwrap();
    assert_eq!(
        resolved,
        one_lane(Lane::Sub),
        "origin params layout does not decide the source effective layout"
    );

    source.layout = Some(Layout::DRUMS);
    let resolved = freeze_for_pattern(Some(&json!([3])), &source, Layout::SUB).unwrap();
    assert_eq!(
        resolved,
        one_lane(Lane::Drums),
        "an explicit pattern layout beats the generator layout"
    );
}

#[test]
fn invalid_and_duplicate_freeze_selections_are_typed_failures_naming_freeze() {
    for value in [json!("melody"), json!(3)] {
        let error = parse_freeze_value(&value).unwrap_err();
        assert_eq!(error, FreezeError::NotArray);
        assert!(error.to_string().contains("freeze"));
    }
    for value in [
        json!(null),
        json!(true),
        json!(1.0),
        json!({}),
        json!([1]),
        json!("3"),
    ] {
        let error = parse_freeze_value(&json!([value])).unwrap_err();
        assert_eq!(error, FreezeError::WrongType);
        assert!(error.to_string().contains("freeze"));
    }
    for (value, expected) in [(0, 0), (5, 5), (-1, -1)] {
        let error = parse_freeze_value(&json!([value])).unwrap_err();
        assert_eq!(error, FreezeError::ChannelOutOfRange(expected));
        assert!(error.to_string().contains("freeze"));
    }
    for token in ["layout", "controls", "Melody"] {
        let error = parse_freeze_value(&json!([token])).unwrap_err();
        assert_eq!(error, FreezeError::UnknownToken(token.to_owned()));
        assert!(error.to_string().contains("freeze"));
    }
    let duplicates = [
        (json!(["melody", "melody"]), Layout::NONE, "melody"),
        (json!(["sub", "sub"]), Layout::SUB, "sub"),
        (json!(["timing", "timing"]), Layout::NONE, "timing"),
        (json!([1, 1]), Layout::NONE, "melody"),
        (json!(["melody", 1]), Layout::NONE, "melody"),
        (json!([1, "melody"]), Layout::NONE, "melody"),
        (json!(["sub", 3]), Layout::SUB, "sub"),
        (json!([3, "sub"]), Layout::SUB, "sub"),
        (json!(["drums", 3]), Layout::DRUMS, "drums"),
    ];
    for (value, layout, expected) in duplicates {
        let error = freeze_from_value(Some(&value), layout).unwrap_err();
        assert_eq!(error, FreezeError::Duplicate(expected), "{value}");
        assert!(error.to_string().contains("freeze"));
    }
}

#[test]
fn each_frozen_lane_copies_complete_stored_cells_and_non_frozen_lanes_regenerate() {
    let library = library();
    let chord = song_chord(&library);
    let params = params(&library, Layout::SUB_DRUMS);
    let source = sentinel_source(&library, &params, Layout::SUB_DRUMS);
    for lane in Lane::ALL {
        let result = run(&source, &params, &library, chord, 6, one_lane(lane))
            .expect("frozen lane regenerates");
        assert_eq!(
            lane_cells(&result, lane),
            lane_cells(&source, lane),
            "{lane:?} frozen cells copy verbatim including controls"
        );
        for other in Lane::ALL {
            if other == lane {
                continue;
            }
            assert_ne!(
                lane_cells(&result, other),
                lane_cells(&source, other),
                "{other:?} regenerates when only {lane:?} is frozen"
            );
        }
    }
}

#[test]
fn frozen_timing_copies_stored_tempo_fields_while_unfrozen_timing_follows_generation() {
    let library = library();
    let chord = song_chord(&library);
    let mut params = params(&library, Layout::NONE);
    params.speed = 192;
    params.meter = Meter { num: 3, den: 4 };
    params.step = 8;
    let mut source = one_bar_pattern(&library, &params, Layout::NONE, 5, "Timing");
    source.steps[0].speed = Some(200);
    source.steps[0].meter = Some(Meter { num: 3, den: 4 });
    source.steps[0].step = Some(8);
    source.steps[7].speed = Some(150);
    source.steps[7].meter = Some(Meter { num: 5, den: 8 });
    source.steps[7].step = Some(4);
    let timing = |pattern: &Pattern| -> Vec<(Option<u16>, Option<Meter>, Option<u8>)> {
        pattern
            .steps
            .iter()
            .map(|step| (step.speed, step.meter, step.step))
            .collect()
    };

    let frozen = run(
        &source,
        &params,
        &library,
        chord,
        6,
        FreezeSet {
            timing: true,
            ..FreezeSet::default()
        },
    )
    .expect("frozen timing regenerates");
    assert_eq!(timing(&frozen), timing(&source));

    let generated = run(&source, &params, &library, chord, 6, FreezeSet::default())
        .expect("generated timing regenerates");
    assert_eq!(generated.steps[0].speed, Some(192));
    assert_eq!(generated.steps[0].meter, Some(Meter { num: 3, den: 4 }));
    assert_eq!(generated.steps[0].step, Some(8));
    for (index, step) in generated.steps.iter().enumerate().skip(1) {
        assert_eq!(
            (step.speed, step.meter, step.step),
            (None, None, None),
            "{index}"
        );
    }
    assert_ne!(timing(&generated), timing(&source));
}
