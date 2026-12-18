//! Validation-reuse coverage at the operation seam: generator blocks,
//! partial generator and preset updates, separate timing values, reference
//! scopes and ordering, generation's confirm gate, and unchanged state on
//! every refusal.

use super::app_with_pattern;
use super::generator_tests::{empty_pool_app, generated_app};
use crate::generator::Timing;
use crate::model::layout::Layout;
use crate::model::song::{GeneratorParams, SongGenerator};
use crate::model::step::Meter;
use crate::ui::operations::{
    ConfirmFlags, GeneratorUpdateFields, OperationRequest, OverrideField, PresetFields, execute,
};

fn generate(generator: SongGenerator, flags: ConfirmFlags) -> OperationRequest {
    OperationRequest::GenerateSong {
        generator: Some(generator),
        flags,
    }
}

fn update_generator(fields: GeneratorUpdateFields) -> OperationRequest {
    OperationRequest::UpdateGenerator { fields }
}

fn update_preset(id: u32, fields: PresetFields) -> OperationRequest {
    OperationRequest::UpdatePreset { id, fields }
}

fn assert_refused(app: &mut crate::ui::App, request: OperationRequest, expected: &str) {
    let song_before = app.song.clone();
    let undo_before = app.undo.len();
    let dirty_before = app.dirty;
    let error = execute(app, request).expect_err("invalid request refused");
    assert_eq!(error.code(), "validation_failed", "{error}");
    let message = error.message();
    assert!(
        message.contains(expected),
        "expected {expected:?} in {message:?}"
    );
    assert_eq!(app.song, song_before, "refusal changes nothing");
    assert_eq!(app.undo.len(), undo_before, "refusal takes no snapshot");
    assert_eq!(app.dirty, dirty_before, "refusal keeps dirty unchanged");
}

#[test]
fn generator_block_uses_model_range_layout_and_preset_wording() {
    let cases: Vec<(fn(&mut SongGenerator), &str)> = vec![
        (
            |generator| generator.speed = 100,
            "generator.speed = 100 is not allowed (allowed: one of 360, 312, 276, 240, 216, 192, 168, 156)",
        ),
        (
            |generator| generator.meter = Meter { num: 2, den: 2 },
            "generator.meter = 202 is not allowed (allowed: 1/8, 1/4, 3/8, 2/4, 5/8, 3/4, 7/8, 4/4, 5/4)",
        ),
        (
            |generator| generator.step = 7,
            "generator.step = 7 is not allowed (allowed: 4, 6, 8, 12, 16, 24, 48)",
        ),
        (
            |generator| generator.bass_quantize = 11,
            "generator.bass_quantize = 11 is not allowed (allowed: 12, 13, 14, 15)",
        ),
        (
            |generator| generator.bass_final_bar = 257,
            "generator.bass_final_bar = 257 is not allowed (allowed: 0..=256)",
        ),
        (
            |generator| generator.drums_final_bar = 257,
            "generator.drums_final_bar = 257 is not allowed (allowed: 0..=256)",
        ),
        (
            |generator| generator.melo_lowest_note = 27,
            "generator.melo_lowest_note = 27 is not allowed (allowed: 28..=33)",
        ),
        (
            |generator| generator.melo_density = 1,
            "generator.melo_density = 1 is not allowed (allowed: 0, 2, 4)",
        ),
        (
            |generator| generator.transpose = 7,
            "generator.transpose = 7 is not allowed (allowed: -5..=6)",
        ),
        (
            |generator| {
                generator.layout = Layout {
                    sub: true,
                    drums: false,
                    reverb: true,
                }
            },
            "generator sets both sub and reverb",
        ),
        (
            |generator| {
                generator.layout = Layout {
                    sub: true,
                    drums: true,
                    reverb: true,
                }
            },
            "generator activates more than two optional lanes",
        ),
        (
            |generator| generator.preset = Some(999_999),
            "generator references missing preset id 999999",
        ),
    ];
    for (break_field, expected) in cases {
        let (_directory, mut app) = empty_pool_app();
        let mut generator = app.song.as_ref().expect("song").generator.clone();
        break_field(&mut generator);
        assert_refused(
            &mut app,
            generate(generator, ConfirmFlags::none()),
            expected,
        );
    }
}

#[test]
fn timing_values_use_model_speed_meter_and_step_wordings() {
    let (_directory, mut app) = empty_pool_app();
    let generator = app.song.as_ref().expect("song").generator.clone();
    let params = GeneratorParams::from(&generator);
    let valid = Timing::from(&generator);
    let cases = [
        (
            Timing {
                speed: 200,
                ..valid
            },
            "timing.speed = 200 is not allowed (allowed: one of 360, 312, 276, 240, 216, 192, 168, 156)",
        ),
        (
            Timing {
                meter: Meter { num: 2, den: 2 },
                ..valid
            },
            "timing.meter = 202 is not allowed (allowed: 1/8, 1/4, 3/8, 2/4, 5/8, 3/4, 7/8, 4/4, 5/4)",
        ),
        (
            Timing { step: 7, ..valid },
            "timing.step = 7 is not allowed (allowed: 4, 6, 8, 12, 16, 24, 48)",
        ),
    ];
    for (timing, expected) in cases {
        assert_refused(
            &mut app,
            OperationRequest::GeneratePattern {
                seed: 42,
                pattern_chord: generator.chord,
                pattern_entry: 0,
                params: params.clone(),
                timing,
                pool_index: None,
                arrangement_slot: None,
            },
            expected,
        );
    }
}

#[test]
fn generator_update_keeps_request_id_order_then_bars_ranges_preset() {
    let (_directory, mut app) = empty_pool_app();
    let library = app.song.as_ref().expect("song").libraries.clone();
    let valid_bass = library.bass[0].id;
    let valid_speed = app.song.as_ref().expect("song").generator.speed;
    let other_speed = if valid_speed == 240 { 216 } else { 240 };
    let missing = 999_999;

    // First-pass named-id check runs before the merged block checks.
    assert_refused(
        &mut app,
        update_generator(GeneratorUpdateFields {
            bass: Some(missing),
            speed: Some(200),
            ..Default::default()
        }),
        "generator references missing bass id 999999",
    );
    // Request ids keep chord, bass, drums, melo_tone, sub_tone order.
    assert_refused(
        &mut app,
        update_generator(GeneratorUpdateFields {
            chord: Some(missing),
            bass: Some(missing),
            ..Default::default()
        }),
        "generator references missing chord id 999999",
    );
    // Bars are checked before the generator ranges.
    assert_refused(
        &mut app,
        update_generator(GeneratorUpdateFields {
            bars: Some(0),
            speed: Some(200),
            ..Default::default()
        }),
        "generator.bars = 0 is not allowed (allowed: 1..=256)",
    );
    // Ranges precede the merged block's preset check.
    assert_refused(
        &mut app,
        update_generator(GeneratorUpdateFields {
            speed: Some(200),
            preset: OverrideField::Set(missing),
            ..Default::default()
        }),
        "generator.speed = 200 is not allowed",
    );
    assert_refused(
        &mut app,
        update_generator(GeneratorUpdateFields {
            bass: Some(valid_bass),
            preset: OverrideField::Set(missing),
            ..Default::default()
        }),
        "generator references missing preset id 999999",
    );

    // Only ids present in the request and the merged preset are consulted:
    // a pre-existing bad baseline id is not newly rejected by a partial edit.
    app.song.as_mut().expect("song").generator.chord = missing;
    let song_before = app.song.clone();
    execute(
        &mut app,
        update_generator(GeneratorUpdateFields {
            speed: Some(other_speed),
            ..Default::default()
        }),
    )
    .expect("request-only reference scope accepts untouched baseline ids");
    assert_eq!(
        app.song.as_ref().expect("song").generator.chord,
        missing,
        "untouched baseline field stays as it was"
    );
    assert_ne!(app.song, song_before);
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
}

#[test]
fn preset_update_uses_model_field_checks_with_preset_context() {
    let (_directory, mut app) = empty_pool_app();
    let id = app.song.as_ref().expect("song").libraries.presets[0].id;
    let cases = [
        (
            PresetFields {
                speed: Some(999),
                ..PresetFields::default()
            },
            format!(
                "preset {id}.speed = 999 is not allowed (allowed: one of 360, 312, 276, 240, 216, 192, 168, 156)"
            ),
        ),
        (
            PresetFields {
                bass_quantize: Some(11),
                ..PresetFields::default()
            },
            format!("preset {id}.bass_quantize = 11 is not allowed (allowed: 12, 13, 14, 15)"),
        ),
        (
            PresetFields {
                melo_lowest_note: Some(34),
                ..PresetFields::default()
            },
            format!("preset {id}.melo_lowest_note = 34 is not allowed (allowed: 28..=33)"),
        ),
        (
            PresetFields {
                melo_density: Some(3),
                ..PresetFields::default()
            },
            format!("preset {id}.melo_density = 3 is not allowed (allowed: 0, 2, 4)"),
        ),
        (
            PresetFields {
                layout: Some(Layout {
                    sub: true,
                    drums: false,
                    reverb: true,
                }),
                ..PresetFields::default()
            },
            format!("preset {id} sets both sub and reverb"),
        ),
    ];
    for (fields, expected) in cases {
        assert_refused(&mut app, update_preset(id, fields), &expected);
    }
    for (field, fields) in [
        (
            "chord",
            PresetFields {
                chord: Some(999_999),
                ..PresetFields::default()
            },
        ),
        (
            "bass",
            PresetFields {
                bass: Some(999_999),
                ..PresetFields::default()
            },
        ),
        (
            "drums",
            PresetFields {
                drums: Some(999_999),
                ..PresetFields::default()
            },
        ),
        (
            "melo_tone",
            PresetFields {
                melo_tone: Some(999_999),
                ..PresetFields::default()
            },
        ),
        (
            "sub_tone",
            PresetFields {
                sub_tone: Some(999_999),
                ..PresetFields::default()
            },
        ),
    ] {
        assert_refused(
            &mut app,
            update_preset(id, fields),
            &format!("preset {id} references missing {field} id 999999"),
        );
    }
    // Request-field checks preserve chord, bass, drums, melo_tone, sub_tone order.
    assert_refused(
        &mut app,
        update_preset(
            id,
            PresetFields {
                sub_tone: Some(999_999),
                bass: Some(999_999),
                ..PresetFields::default()
            },
        ),
        &format!("preset {id} references missing bass id 999999"),
    );
    // Ranges validate before the preset existence lookup.
    assert_refused(
        &mut app,
        update_preset(
            999_999,
            PresetFields {
                speed: Some(999),
                ..PresetFields::default()
            },
        ),
        "preset 999999.speed = 999 is not allowed",
    );
    // Only fields present in the request are consulted: a pre-existing bad
    // reference on the stored preset is not newly rejected by another field.
    let current_speed = app.song.as_ref().expect("song").libraries.presets[0].speed;
    let other_speed = if current_speed == 240 { 216 } else { 240 };
    app.song.as_mut().expect("song").libraries.presets[0].bass = 999_999;
    execute(
        &mut app,
        update_preset(
            id,
            PresetFields {
                speed: Some(other_speed),
                ..PresetFields::default()
            },
        ),
    )
    .expect("request-only reference scope accepts untouched stored references");
    assert_eq!(
        app.song.as_ref().expect("song").libraries.presets[0].bass,
        999_999
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
}

#[test]
fn generation_bars_still_validate_after_the_confirm_gate() {
    let (_directory, mut app, _id) = app_with_pattern();
    let mut invalid = app.song.as_ref().expect("song").generator.clone();
    invalid.bars = 0;
    app.song.as_mut().expect("song").generator.bars = 0;
    let before = app.song.clone();

    // The confirm gate still precedes the generator's bars validation.
    for request in [
        generate(invalid.clone(), ConfirmFlags::none()),
        OperationRequest::GenerateSong {
            generator: None,
            flags: ConfirmFlags::none(),
        },
    ] {
        let error = execute(&mut app, request).expect_err("confirm still required");
        assert_eq!(error.code(), "confirmation_needed", "{error}");
        assert_eq!(app.song, before);
        assert!(app.undo.is_empty() && !app.dirty);
    }

    // Confirmed generation reaches the generator, whose bars check rejects.
    for request in [
        generate(invalid, ConfirmFlags::confirmed()),
        OperationRequest::GenerateSong {
            generator: None,
            flags: ConfirmFlags::confirmed(),
        },
    ] {
        let error = execute(&mut app, request).expect_err("invalid bars refused");
        assert_eq!(error.code(), "validation_failed", "{error}");
        assert!(
            error.message().contains("generation length 0 bars"),
            "{error}"
        );
        assert_eq!(app.song, before, "nothing changes");
        assert!(app.undo.is_empty() && !app.dirty);
    }
}

#[test]
fn generation_reference_scope_stays_preset_only() {
    // Missing non-preset ids were accepted by generation pre-validation
    // before this reuse and stay accepted: the model's full generator
    // reference check is not applied here.
    let (_directory, mut app) = empty_pool_app();
    let generator = app.song.as_ref().expect("song").generator.clone();
    let mut params = GeneratorParams::from(&generator);
    params.chord = 999_999;
    params.melo_tone = 999_999;
    params.sub_tone = 999_999;
    execute(
        &mut app,
        OperationRequest::GeneratePattern {
            seed: 42,
            pattern_chord: generator.chord,
            pattern_entry: 0,
            params: params.clone(),
            timing: Timing::from(&generator),
            pool_index: None,
            arrangement_slot: None,
        },
    )
    .expect("generation pre-validation consults only the preset reference");
    assert_eq!(app.undo.len(), 1);

    // Over a non-empty pool the preset shortcut still validates before confirm.
    let (_directory, mut app, _id) = app_with_pattern();
    let mut invalid = app.song.as_ref().expect("song").generator.clone();
    invalid.preset = Some(999_999);
    let error = execute(&mut app, generate(invalid, ConfirmFlags::none()))
        .expect_err("missing preset rejects before confirm");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(
        error.message(),
        "generator references missing preset id 999999"
    );
    assert!(app.undo.is_empty() && !app.dirty);
}

#[test]
fn regeneration_keeps_reference_scope_and_override_order() {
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
        pattern.origin.as_mut().expect("origin").params.chord = 999_999;
    }
    execute(
        &mut app,
        OperationRequest::RegeneratePattern {
            pattern_id: id,
            keep_seed: true,
            seed: None,
            dry_run: true,
            overrides: None,
            freeze: Vec::new(),
        },
    )
    .expect("regeneration does not consult the generator chord reference");

    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let error = execute(
        &mut app,
        OperationRequest::RegeneratePattern {
            pattern_id: id,
            keep_seed: true,
            seed: None,
            dry_run: false,
            overrides: Some(crate::ui::operations::RegenOverrides {
                bass: Some(999_999),
                drums: Some(999_999),
                ..Default::default()
            }),
            freeze: Vec::new(),
        },
    )
    .expect_err("missing override references reject");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(
        error.message(),
        "overrides.bass references missing bass id 999999"
    );
}
