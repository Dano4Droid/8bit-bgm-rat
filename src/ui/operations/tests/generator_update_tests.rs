//! Partial generator updates (`update_generator`, ticket 05) at the
//! operation seam: only present fields change, validation is
//! all-or-nothing before any mutation, `preset` is triple-state and
//! never auto-clears, and a real change takes exactly one snapshot.

use super::generator_tests::empty_pool_app;
use crate::model::layout::Layout;
use crate::model::note::SONG_SPEEDS;
use crate::model::song::SongGenerator;
use crate::model::step::Meter;
use crate::ui::App;
use crate::ui::operations::{
    GeneratorUpdateFields, OperationOutput, OperationRequest, OverrideField, execute,
};

fn baseline(app: &App) -> SongGenerator {
    app.song.as_ref().expect("song").generator.clone()
}

fn stored(app: &App) -> SongGenerator {
    baseline(app)
}

fn other_speed(current: u16) -> u16 {
    SONG_SPEEDS
        .iter()
        .copied()
        .find(|speed| *speed != current)
        .expect("a second song speed")
}

fn other_density(current: u8) -> u8 {
    [0, 2, 4]
        .into_iter()
        .find(|value| *value != current)
        .expect("a second density")
}

fn first_preset(app: &App) -> u32 {
    app.song
        .as_ref()
        .expect("song")
        .libraries
        .presets
        .first()
        .expect("a preset")
        .id
}

/// A clean app whose stored generator carries a preset, so the
/// triple-state cases start from a known preset value.
fn app_with_preset() -> (tempfile::TempDir, App, SongGenerator, u32) {
    let (directory, mut app) = empty_pool_app();
    let preset = first_preset(&app);
    app.song.as_mut().expect("song").generator.preset = Some(preset);
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    let pinned = baseline(&app);
    (directory, app, pinned, preset)
}

fn update(fields: GeneratorUpdateFields) -> OperationRequest {
    OperationRequest::UpdateGenerator { fields }
}

fn assert_rejected(app: &mut App, fields: GeneratorUpdateFields, token: &str) -> String {
    let before = stored(app);
    let error = execute(app, update(fields)).expect_err("invalid update refused");
    assert_eq!(error.code(), "validation_failed");
    let message = error.message();
    assert!(message.contains(token), "error names {token}: {message}");
    assert_eq!(stored(app), before, "a refused update applies nothing");
    assert!(app.undo.is_empty() && !app.dirty, "no snapshot, no dirty");
    message
}

#[test]
fn partial_update_changes_only_present_fields_with_one_undo_step() {
    let (_directory, mut app) = empty_pool_app();
    let before = baseline(&app);
    let speed = other_speed(before.speed);
    let density = other_density(before.melo_density);

    let output = execute(
        &mut app,
        update(GeneratorUpdateFields {
            seed: Some(u64::MAX),
            speed: Some(speed),
            melo_density: Some(density),
            ..Default::default()
        }),
    )
    .expect("partial update applies");

    let mut expected = before.clone();
    expected.seed = u64::MAX;
    expected.speed = speed;
    expected.melo_density = density;
    match &output {
        OperationOutput::GeneratorUpdated { generator, changed } => {
            assert!(changed);
            assert_eq!(generator, &expected, "only the present fields moved");
        }
        other => panic!("expected GeneratorUpdated, got {other:?}"),
    }
    assert_eq!(output.summary().as_deref(), Some("Updated generator"));
    assert_eq!(stored(&app), expected);
    assert_eq!(app.undo.len(), 1, "exactly one snapshot");
    assert!(app.dirty);

    app.undo();
    assert_eq!(stored(&app), before, "one undo restores the prior block");
    assert!(app.undo.is_empty());
}

#[test]
fn empty_and_identical_payloads_are_reported_noops() {
    let (_directory, mut app) = empty_pool_app();
    let before = baseline(&app);

    let output = execute(&mut app, update(GeneratorUpdateFields::default())).expect("empty update");
    match &output {
        OperationOutput::GeneratorUpdated { generator, changed } => {
            assert!(!changed);
            assert_eq!(generator, &before, "the full block rides along");
        }
        other => panic!("expected GeneratorUpdated, got {other:?}"),
    }
    assert_eq!(output.summary(), None);
    assert!(app.undo.is_empty() && !app.dirty);

    let mut identical = GeneratorUpdateFields {
        seed: Some(before.seed),
        bars: Some(before.bars),
        speed: Some(before.speed),
        step: Some(before.step),
        melo_density: Some(before.melo_density),
        preset: match before.preset {
            Some(id) => OverrideField::Set(id),
            None => OverrideField::Clear,
        },
        ..Default::default()
    };
    identical.meter = Some(before.meter);
    identical.layout = Some(before.layout);
    let output = execute(&mut app, update(identical)).expect("identical update");
    assert!(matches!(
        output,
        OperationOutput::GeneratorUpdated { changed: false, .. }
    ));
    assert_eq!(output.summary(), None);
    assert_eq!(stored(&app), before);
    assert!(app.undo.is_empty() && !app.dirty);
}

#[test]
fn mid_payload_error_applies_nothing() {
    let (_directory, mut app) = empty_pool_app();

    let speed = other_speed(baseline(&app).speed);
    assert_rejected(
        &mut app,
        GeneratorUpdateFields {
            seed: Some(7),
            speed: Some(speed),
            melo_density: Some(3),
            ..Default::default()
        },
        "melo_density",
    );
}

#[test]
fn preset_is_triple_state_and_never_auto_clears() {
    // Absent keeps the preset, even with other fields present.
    let (_directory, mut app, _before, preset) = app_with_preset();
    let speed = other_speed(baseline(&app).speed);
    let output = execute(
        &mut app,
        update(GeneratorUpdateFields {
            speed: Some(speed),
            ..Default::default()
        }),
    )
    .expect("speed-only update");
    match &output {
        OperationOutput::GeneratorUpdated { generator, .. } => {
            assert_eq!(generator.preset, Some(preset), "no auto-clear");
        }
        other => panic!("expected GeneratorUpdated, got {other:?}"),
    }
    assert_eq!(stored(&app).preset, Some(preset));

    // Null clears it.
    let (_directory, mut app, _before, _preset) = app_with_preset();
    let output = execute(
        &mut app,
        update(GeneratorUpdateFields {
            preset: OverrideField::Clear,
            ..Default::default()
        }),
    )
    .expect("preset clear");
    assert!(matches!(
        output,
        OperationOutput::GeneratorUpdated { changed: true, .. }
    ));
    assert_eq!(stored(&app).preset, None);

    // A value sets it.
    let (_directory, mut app, _before, preset) = app_with_preset();
    app.song.as_mut().expect("song").generator.preset = None;
    app.undo.clear();
    app.dirty = false;
    let output = execute(
        &mut app,
        update(GeneratorUpdateFields {
            preset: OverrideField::Set(preset),
            ..Default::default()
        }),
    )
    .expect("preset set");
    assert!(matches!(
        output,
        OperationOutput::GeneratorUpdated { changed: true, .. }
    ));
    assert_eq!(stored(&app).preset, Some(preset));
}

#[test]
fn unknown_library_ids_are_rejected_naming_the_field() {
    let (_directory, mut app) = empty_pool_app();
    let missing = 999_999;
    for (token, fields) in [
        (
            "chord",
            GeneratorUpdateFields {
                chord: Some(missing),
                ..Default::default()
            },
        ),
        (
            "bass",
            GeneratorUpdateFields {
                bass: Some(missing),
                ..Default::default()
            },
        ),
        (
            "drums",
            GeneratorUpdateFields {
                drums: Some(missing),
                ..Default::default()
            },
        ),
        (
            "melo_tone",
            GeneratorUpdateFields {
                melo_tone: Some(missing),
                ..Default::default()
            },
        ),
        (
            "sub_tone",
            GeneratorUpdateFields {
                sub_tone: Some(missing),
                ..Default::default()
            },
        ),
        (
            "preset",
            GeneratorUpdateFields {
                preset: OverrideField::Set(missing),
                ..Default::default()
            },
        ),
    ] {
        assert_rejected(&mut app, fields, token);
    }
}

#[test]
fn meter_and_layout_are_whole_values_with_legal_sets() {
    let (_directory, mut app) = empty_pool_app();

    assert_rejected(
        &mut app,
        GeneratorUpdateFields {
            meter: Some(Meter { num: 2, den: 2 }),
            ..Default::default()
        },
        "meter",
    );
    assert_rejected(
        &mut app,
        GeneratorUpdateFields {
            layout: Some(Layout {
                sub: true,
                drums: false,
                reverb: true,
            }),
            ..Default::default()
        },
        "layout",
    );

    let output = execute(
        &mut app,
        update(GeneratorUpdateFields {
            meter: Some(Meter { num: 3, den: 4 }),
            layout: Some(Layout::DRUMS_REVERB),
            ..Default::default()
        }),
    )
    .expect("legal meter and layout apply");
    assert!(matches!(
        output,
        OperationOutput::GeneratorUpdated { changed: true, .. }
    ));
    assert_eq!(stored(&app).meter, Meter { num: 3, den: 4 });
    assert_eq!(stored(&app).layout, Layout::DRUMS_REVERB);
}

#[test]
fn each_range_is_enforced_naming_the_field() {
    let (_directory, mut app) = empty_pool_app();
    let cases: Vec<(&str, GeneratorUpdateFields)> = vec![
        (
            "bars",
            GeneratorUpdateFields {
                bars: Some(0),
                ..Default::default()
            },
        ),
        (
            "bars",
            GeneratorUpdateFields {
                bars: Some(257),
                ..Default::default()
            },
        ),
        (
            "speed",
            GeneratorUpdateFields {
                speed: Some(200),
                ..Default::default()
            },
        ),
        (
            "step",
            GeneratorUpdateFields {
                step: Some(7),
                ..Default::default()
            },
        ),
        (
            "bass_quantize",
            GeneratorUpdateFields {
                bass_quantize: Some(11),
                ..Default::default()
            },
        ),
        (
            "bass_quantize",
            GeneratorUpdateFields {
                bass_quantize: Some(16),
                ..Default::default()
            },
        ),
        (
            "bass_final_bar",
            GeneratorUpdateFields {
                bass_final_bar: Some(257),
                ..Default::default()
            },
        ),
        (
            "drums_final_bar",
            GeneratorUpdateFields {
                drums_final_bar: Some(257),
                ..Default::default()
            },
        ),
        (
            "melo_lowest_note",
            GeneratorUpdateFields {
                melo_lowest_note: Some(27),
                ..Default::default()
            },
        ),
        (
            "melo_lowest_note",
            GeneratorUpdateFields {
                melo_lowest_note: Some(34),
                ..Default::default()
            },
        ),
        (
            "melo_density",
            GeneratorUpdateFields {
                melo_density: Some(1),
                ..Default::default()
            },
        ),
        (
            "transpose",
            GeneratorUpdateFields {
                transpose: Some(-6),
                ..Default::default()
            },
        ),
        (
            "transpose",
            GeneratorUpdateFields {
                transpose: Some(7),
                ..Default::default()
            },
        ),
    ];
    for (token, fields) in cases {
        assert_rejected(&mut app, fields, token);
    }
}
