//! Override validation at the operation seam: missing library references,
//! out-of-range fields, illegal layouts and inherited baseline failures leave
//! the song, pool and undo state untouched.

use super::generator_tests::generated_app;
use crate::model::ids::PatternId;
use crate::model::layout::Layout;
use crate::ui::operations::{OperationRequest, RegenOverrides, execute};

fn regen(
    pattern_id: PatternId,
    keep_seed: bool,
    seed: Option<u64>,
    dry_run: bool,
    overrides: Option<RegenOverrides>,
    freeze: Vec<crate::generator::FreezeToken>,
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

#[test]
fn missing_override_library_references_and_bad_overrides_reject_before_mutation() {
    for (field, overrides) in [
        (
            "bass",
            RegenOverrides {
                bass: Some(999_999),
                ..RegenOverrides::default()
            },
        ),
        (
            "drums",
            RegenOverrides {
                drums: Some(999_999),
                ..RegenOverrides::default()
            },
        ),
        (
            "melo_tone",
            RegenOverrides {
                melo_tone: Some(999_999),
                ..RegenOverrides::default()
            },
        ),
        (
            "sub_tone",
            RegenOverrides {
                sub_tone: Some(999_999),
                ..RegenOverrides::default()
            },
        ),
    ] {
        let (_directory, mut app, ids) = generated_app();
        let id = ids[0];
        let before = app.song.clone();
        let error = execute(
            &mut app,
            regen(id, false, None, false, Some(overrides), Vec::new()),
        )
        .expect_err("missing override reference rejects");
        assert_eq!(error.code(), "validation_failed");
        assert!(
            error.message().contains(&format!("overrides.{field}")),
            "names overrides.{field}: {}",
            error.message()
        );
        assert_eq!(app.song, before);
        assert!(app.undo.is_empty() && !app.dirty);
    }

    for (token, overrides) in [
        (
            "overrides.bass_quantize",
            RegenOverrides {
                bass_quantize: Some(11),
                ..RegenOverrides::default()
            },
        ),
        (
            "overrides.melo_lowest_note",
            RegenOverrides {
                melo_lowest_note: Some(34),
                ..RegenOverrides::default()
            },
        ),
        (
            "overrides.melo_density",
            RegenOverrides {
                melo_density: Some(3),
                ..RegenOverrides::default()
            },
        ),
        (
            "overrides.transpose",
            RegenOverrides {
                transpose: Some(7),
                ..RegenOverrides::default()
            },
        ),
        (
            "overrides.layout",
            RegenOverrides {
                layout: Some(Layout {
                    sub: true,
                    drums: false,
                    reverb: true,
                }),
                ..RegenOverrides::default()
            },
        ),
    ] {
        let (_directory, mut app, ids) = generated_app();
        let before = app.song.clone();
        let error = execute(
            &mut app,
            regen(ids[0], false, None, false, Some(overrides), Vec::new()),
        )
        .expect_err("bad override value rejects");
        assert_eq!(error.code(), "validation_failed");
        assert!(
            error.message().contains(token),
            "names {token}: {}",
            error.message()
        );
        assert_eq!(app.song, before);
        assert!(app.undo.is_empty() && !app.dirty);
    }
}

#[test]
fn inherited_baseline_failures_name_the_baseline_context_and_mutate_nothing() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    app.song
        .as_mut()
        .expect("song")
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern")
        .origin
        .as_mut()
        .expect("origin")
        .params
        .bass = 999_999;
    let before = app.song.clone();
    let error = execute(&mut app, regen(id, false, None, true, None, Vec::new()))
        .expect_err("bad inherited origin reference rejects");
    assert_eq!(error.code(), "validation_failed");
    let message = error.message();
    assert!(
        message.contains("origin.params") && message.contains("bass"),
        "{message}"
    );
    assert_eq!(app.song, before);
    assert!(app.undo.is_empty() && !app.dirty);

    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    {
        let song = app.song.as_mut().expect("song");
        song.generator.bass = 999_999;
        song.patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .expect("pattern")
            .origin = None;
    }
    let before = app.song.clone();
    let error = execute(&mut app, regen(id, false, None, false, None, Vec::new()))
        .expect_err("bad inherited generator reference rejects");
    assert_eq!(error.code(), "validation_failed");
    let message = error.message();
    assert!(
        message.contains("generator") && message.contains("bass"),
        "{message}"
    );
    assert_eq!(app.song, before);
    assert!(app.undo.is_empty() && !app.dirty);
}

#[test]
fn inherited_baseline_preset_reference_validation_stays_like_the_legacy_path() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    app.song
        .as_mut()
        .expect("song")
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern")
        .origin
        .as_mut()
        .expect("origin")
        .params
        .preset = Some(999_999);
    let before = app.song.clone();
    let error = execute(&mut app, regen(id, false, None, false, None, Vec::new()))
        .expect_err("missing inherited origin preset rejects");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(
        error.message(),
        "origin.params references missing preset id 999999"
    );
    assert_eq!(app.song, before);
    assert!(app.undo.is_empty() && !app.dirty);

    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    {
        let song = app.song.as_mut().expect("song");
        song.generator.preset = Some(999_999);
        song.patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .expect("pattern")
            .origin = None;
    }
    let before = app.song.clone();
    let error = execute(&mut app, regen(id, false, None, true, None, Vec::new()))
        .expect_err("missing inherited generator preset rejects");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(
        error.message(),
        "generator references missing preset id 999999"
    );
    assert_eq!(app.song, before);
    assert!(app.undo.is_empty() && !app.dirty);
}
