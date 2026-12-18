use super::regen_rows::one_bar_pattern;
use super::regeneration::run;
use super::*;
use crate::generator::FreezeSet;
use crate::model::validation::ValidationError;

#[test]
fn merged_params_validate_ranges_layout_and_references_without_mutating_inputs() {
    let library = library();
    let chord = song_chord(&library);
    let base = params(&library, Layout::SUB_DRUMS);
    let source = one_bar_pattern(&library, &base, Layout::SUB_DRUMS, 5, "Validate");
    let source_before = source.clone();
    let base_before = base.clone();

    let ranges: Vec<(&str, GeneratorParams)> = vec![
        ("speed", {
            let mut p = base.clone();
            p.speed = 9999;
            p
        }),
        ("meter", {
            let mut p = base.clone();
            p.meter = Meter { num: 2, den: 3 };
            p
        }),
        ("step", {
            let mut p = base.clone();
            p.step = 7;
            p
        }),
        ("bass_quantize", {
            let mut p = base.clone();
            p.bass_quantize = 11;
            p
        }),
        ("bass_final_bar", {
            let mut p = base.clone();
            p.bass_final_bar = 257;
            p
        }),
        ("drums_final_bar", {
            let mut p = base.clone();
            p.drums_final_bar = 257;
            p
        }),
        ("melo_lowest_note", {
            let mut p = base.clone();
            p.melo_lowest_note = 27;
            p
        }),
        ("melo_density", {
            let mut p = base.clone();
            p.melo_density = 1;
            p
        }),
        ("transpose", {
            let mut p = base.clone();
            p.transpose = -6;
            p
        }),
    ];
    for (field, invalid) in ranges {
        let error = run(
            &source,
            &invalid,
            &library,
            chord,
            6,
            FreezeSet::default(),
            None,
            None,
        )
        .expect_err("invalid range rejects");
        match error {
            GeneratorError::InvalidParams(ValidationError::OutOfRange {
                field: actual, ..
            }) => assert_eq!(actual, field),
            other => panic!("expected out-of-range for {field}, got {other:?}"),
        }
    }

    let mut bad_layout = base.clone();
    bad_layout.layout = Layout {
        sub: true,
        drums: false,
        reverb: true,
    };
    let error = run(
        &source,
        &bad_layout,
        &library,
        chord,
        6,
        FreezeSet::default(),
        None,
        None,
    )
    .expect_err("illegal merged layout rejects");
    assert_eq!(
        error,
        GeneratorError::InvalidParams(ValidationError::LayoutSubWithReverb {
            context: "origin.params".into(),
        })
    );

    let error = run(
        &source,
        &base,
        &library,
        chord,
        6,
        FreezeSet::default(),
        Some(Layout {
            sub: true,
            drums: false,
            reverb: true,
        }),
        None,
    )
    .expect_err("illegal layout override rejects");
    assert_eq!(
        error,
        GeneratorError::InvalidParams(ValidationError::LayoutSubWithReverb {
            context: "origin.params".into(),
        })
    );

    let references: Vec<(&'static str, GeneratorParams)> = vec![
        ("bass", {
            let mut p = base.clone();
            p.bass = 999;
            p
        }),
        ("drums", {
            let mut p = base.clone();
            p.drums = 999;
            p
        }),
        ("melo_tone", {
            let mut p = base.clone();
            p.melo_tone = 999;
            p
        }),
        ("sub_tone", {
            let mut p = base.clone();
            p.layout = Layout::NONE;
            p.sub_tone = 999;
            p
        }),
    ];
    for (kind, invalid) in references {
        let error = run(
            &source,
            &invalid,
            &library,
            chord,
            6,
            FreezeSet::default(),
            None,
            None,
        )
        .expect_err("missing library reference rejects");
        assert_eq!(
            error,
            GeneratorError::InvalidParams(ValidationError::MissingReference {
                context: "origin.params".into(),
                kind,
                id: 999,
            })
        );
    }

    assert_eq!(
        source, source_before,
        "failed regeneration leaves source intact"
    );
    assert_eq!(
        base, base_before,
        "failed regeneration leaves params intact"
    );
}

#[test]
fn validation_context_names_the_supplied_override_context() {
    let library = library();
    let chord = song_chord(&library);
    let params = params(&library, Layout::DRUMS);
    let source = one_bar_pattern(&library, &params, Layout::DRUMS, 5, "Context");
    let mut invalid = params.clone();
    invalid.bass = 999;
    let error = crate::generator::regenerate_bar(&crate::generator::RegenerationInput {
        pattern: &source,
        params: &invalid,
        rows: None,
        layout: Some(Layout::SUB_DRUMS),
        library: &library,
        song_chord: chord,
        seed: 6,
        defaults: super::regeneration::DEFAULTS,
        freeze: FreezeSet::default(),
        params_context: "overrides",
    })
    .expect_err("missing override reference rejects");
    assert_eq!(
        error,
        GeneratorError::InvalidParams(ValidationError::MissingReference {
            context: "overrides".into(),
            kind: "bass",
            id: 999,
        })
    );
}

#[test]
fn identical_inputs_produce_deterministic_output() {
    let library = library();
    let chord = song_chord(&library);
    let params = params(&library, Layout::DRUMS_REVERB);
    let mut source = one_bar_pattern(&library, &params, Layout::DRUMS_REVERB, 5, "Stable");
    source.origin.as_mut().unwrap().entries = vec![3, 1, 3];
    source.steps[2].melody.note = LaneNote::Pitch(36);
    source.steps[7].drums.note = LaneNote::DrumKey(crate::model::note::DrumKey::new(3).unwrap());
    let freeze = FreezeSet {
        melody: true,
        timing: true,
        ..FreezeSet::default()
    };
    let first = run(
        &source,
        &params,
        &library,
        chord,
        9,
        freeze,
        Some(Layout::SUB_DRUMS),
        Some((RowChoice::Final, RowChoice::Basic)),
    )
    .expect("first regeneration succeeds");
    let second = run(
        &source,
        &params,
        &library,
        chord,
        9,
        freeze,
        Some(Layout::SUB_DRUMS),
        Some((RowChoice::Final, RowChoice::Basic)),
    )
    .expect("second regeneration succeeds");
    assert_eq!(first, second);
}
