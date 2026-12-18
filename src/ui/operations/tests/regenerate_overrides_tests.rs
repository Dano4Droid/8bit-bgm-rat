//! Extended `regenerate_pattern` partial overrides at the operation seam:
//! origin/current-generator baselines, row and layout precedence, library and
//! range validation before mutation, legacy melody overlays, provenance and
//! commit lifecycle.

use super::generator_tests::generated_app;
use crate::generator::FreezeToken;
use crate::model::ids::PatternId;
use crate::model::layout::Layout;
use crate::model::song::{GeneratorParams, RowChoice};
use crate::model::step::Meter;
use crate::ui::App;
use crate::ui::operations::{OperationOutput, OperationRequest, RegenOverrides, execute};

fn regen(
    pattern_id: PatternId,
    keep_seed: bool,
    seed: Option<u64>,
    dry_run: bool,
    overrides: Option<RegenOverrides>,
    freeze: Vec<FreezeToken>,
) -> OperationRequest {
    OperationRequest::RegeneratePattern {
        pattern_id,
        keep_seed,
        seed,
        dry_run,
        overrides,
        freeze,
    }
}

fn source(app: &App, id: PatternId) -> crate::model::song::Pattern {
    app.song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern")
        .clone()
}

#[test]
fn partial_overrides_layer_over_origin_params_rows_layout_seed_and_entries() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let before = source(&app, id);
    {
        let pattern = app
            .song
            .as_mut()
            .expect("song")
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .expect("pattern");
        let origin = pattern.origin.as_mut().expect("origin");
        origin.entries = vec![5, 2, 5, 1];
        origin.bass_row = RowChoice::Basic;
        origin.drums_row = RowChoice::Final;
    }
    let overrides = RegenOverrides {
        bass: Some(5),
        drums: Some(3),
        bass_quantize: Some(13),
        melo_tone: Some(12),
        sub_tone: Some(13),
        melo_lowest_note: Some(31),
        melo_density: Some(4),
        melo_use16: Some(false),
        transpose: Some(4),
        layout: Some(Layout::DRUMS),
        bass_row: Some(RowChoice::Final),
        drums_row: Some(RowChoice::Basic),
    };
    let output = execute(
        &mut app,
        regen(id, false, Some(77), false, Some(overrides), Vec::new()),
    )
    .expect("overrides regeneration commits");
    let name = before.name.clone();
    assert_eq!(
        output.summary().as_deref(),
        Some(format!("Regenerated pattern \"{name}\"").as_str())
    );
    let OperationOutput::PatternRegenerated {
        pattern_id,
        seed,
        candidate,
        ..
    } = output
    else {
        panic!("expected committed regeneration");
    };
    assert_eq!(pattern_id, id);
    assert_eq!(seed, 77);
    assert!(candidate.warnings.len() <= 1);

    let stored = source(&app, id);
    let mut expected_params = before.origin.as_ref().expect("origin").params.clone();
    expected_params.bass = 5;
    expected_params.drums = 3;
    expected_params.bass_quantize = 13;
    expected_params.melo_tone = 12;
    expected_params.sub_tone = 13;
    expected_params.melo_lowest_note = 31;
    expected_params.melo_density = 4;
    expected_params.melo_use16 = false;
    expected_params.transpose = 4;
    expected_params.layout = Layout::DRUMS;
    let origin = stored.origin.as_ref().expect("origin");
    assert_eq!(origin.seed, 77);
    assert_eq!(origin.params, expected_params);
    assert_eq!(origin.bass_row, RowChoice::Final);
    assert_eq!(origin.drums_row, RowChoice::Basic);
    assert_eq!(origin.entries, vec![1, 2, 5]);
    assert_eq!(stored.layout, Some(Layout::DRUMS));
    assert_eq!(stored.id, before.id);
    assert_eq!(stored.name, before.name);
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
}

#[test]
fn omitted_overrides_preserve_source_layout_rows_and_params() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let before = source(&app, id);
    {
        let pattern = app
            .song
            .as_mut()
            .expect("song")
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .expect("pattern");
        pattern.layout = Some(Layout::REVERB);
        let origin = pattern.origin.as_mut().expect("origin");
        origin.bass_row = RowChoice::Final;
        origin.drums_row = RowChoice::Basic;
        origin.entries = vec![3, 3, 0];
    }
    let overrides = Some(RegenOverrides {
        melo_density: Some(0),
        ..RegenOverrides::default()
    });
    execute(
        &mut app,
        regen(id, true, None, false, overrides, Vec::new()),
    )
    .expect("single-key overlay commits");
    let stored = source(&app, id);
    let mut expected_params = before.origin.as_ref().expect("origin").params.clone();
    expected_params.melo_density = 0;
    expected_params.layout = Layout::REVERB;
    let origin = stored.origin.as_ref().expect("origin");
    assert_eq!(stored.layout, Some(Layout::REVERB));
    assert_eq!(origin.params, expected_params);
    assert_eq!(origin.bass_row, RowChoice::Final);
    assert_eq!(origin.drums_row, RowChoice::Basic);
    assert_eq!(origin.entries, vec![0, 3]);
    assert_eq!(origin.seed, before.origin.as_ref().expect("origin").seed);
}

#[test]
fn originless_baseline_uses_current_generator_values_and_basic_rows() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    {
        let song = app.song.as_mut().expect("song");
        let generator = &mut song.generator;
        generator.preset = None;
        generator.seed = 12;
        generator.share_identical = false;
        generator.speed = 192;
        generator.meter = Meter { num: 3, den: 4 };
        generator.step = 8;
        generator.chord = 0;
        generator.bass = 6;
        generator.bass_quantize = 15;
        generator.bass_final_bar = 3;
        generator.drums = 2;
        generator.drums_final_bar = 5;
        generator.melo_tone = 14;
        generator.sub_tone = 4;
        generator.melo_lowest_note = 33;
        generator.melo_density = 0;
        generator.melo_use16 = false;
        generator.transpose = -5;
        generator.layout = Layout::REVERB;
        song.patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .expect("pattern")
            .origin = None;
        song.patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .expect("pattern")
            .layout = None;
    }
    let overrides = RegenOverrides {
        melo_use16: Some(true),
        transpose: Some(2),
        layout: Some(Layout::DRUMS),
        bass_row: Some(RowChoice::Final),
        ..RegenOverrides::default()
    };
    let output = execute(
        &mut app,
        regen(id, false, None, false, Some(overrides), Vec::new()),
    )
    .expect("origin-less regeneration commits");
    let OperationOutput::PatternRegenerated { seed, .. } = output else {
        panic!("expected committed regeneration");
    };
    assert_eq!(seed, 13, "generator seed 12 + 1");
    let stored = source(&app, id);
    assert_eq!(stored.layout, Some(Layout::DRUMS));
    let origin = stored.origin.as_ref().expect("origin");
    assert_eq!(origin.seed, 13);
    assert_eq!(origin.bass_row, RowChoice::Final);
    assert_eq!(origin.drums_row, RowChoice::Basic);
    assert_eq!(origin.entries, Vec::<usize>::new());
    assert_eq!(
        origin.params,
        GeneratorParams {
            preset: None,
            share_identical: false,
            speed: 192,
            meter: Meter { num: 3, den: 4 },
            step: 8,
            chord: 0,
            bass: 6,
            bass_quantize: 15,
            bass_final_bar: 3,
            drums: 2,
            drums_final_bar: 5,
            melo_tone: 14,
            sub_tone: 4,
            melo_lowest_note: 33,
            melo_density: 0,
            melo_use16: true,
            transpose: 2,
            layout: Layout::DRUMS,
        }
    );
}

#[test]
fn legacy_three_key_overlay_matches_old_behavior_and_now_allows_partial_keys() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let before = source(&app, id);
    execute(
        &mut app,
        regen(
            id,
            true,
            None,
            false,
            Some(RegenOverrides {
                melo_density: Some(4),
                melo_use16: Some(false),
                melo_lowest_note: Some(30),
                ..RegenOverrides::default()
            }),
            Vec::new(),
        ),
    )
    .expect("legacy three-key overlay commits");
    let stored = source(&app, id);
    let mut expected = before.origin.as_ref().expect("origin").params.clone();
    expected.melo_density = 4;
    expected.melo_use16 = false;
    expected.melo_lowest_note = 30;
    assert_eq!(stored.origin.as_ref().expect("origin").params, expected);
    assert_eq!(
        stored.origin.as_ref().expect("origin").seed,
        before.origin.as_ref().expect("origin").seed
    );

    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let before = source(&app, id);
    execute(
        &mut app,
        regen(
            id,
            true,
            None,
            false,
            Some(RegenOverrides {
                melo_lowest_note: Some(31),
                ..RegenOverrides::default()
            }),
            Vec::new(),
        ),
    )
    .expect("partial one-key overlay commits");
    let mut expected = before.origin.as_ref().expect("origin").params.clone();
    expected.melo_lowest_note = 31;
    assert_eq!(
        source(&app, id).origin.as_ref().expect("origin").params,
        expected,
        "omitted melody keys keep baseline values"
    );
}
