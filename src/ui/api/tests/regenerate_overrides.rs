//! `regenerate_pattern` partial overrides and freeze parsing over the existing
//! parse seam: full generator settings/row choices, null/unknown/range/layout
//! rejection, and typed freeze selector rejections.

use serde_json::{Value, json};

use super::library_generator::post;
use super::started_app;
use crate::generator::FreezeToken;
use crate::model::layout::Layout;
use crate::model::song::RowChoice;
use crate::model::step::Lane;
use crate::ui::api::ApiRejection;
use crate::ui::api::parse::parse_operation;
use crate::ui::operations::{OperationRequest, RegenOverrides};

fn parse(body: Value) -> Result<OperationRequest, ApiRejection> {
    parse_operation("regenerate_pattern", &body)
}

fn parse_overrides(overrides: Value) -> Result<Option<RegenOverrides>, ApiRejection> {
    let OperationRequest::RegeneratePattern { overrides, .. } = parse(json!({
        "pattern_id": 1,
        "overrides": overrides,
    }))?
    else {
        panic!("expected regenerate request");
    };
    Ok(overrides)
}

fn assert_override_rejected(value: Value, token: &str) {
    let error = parse_overrides(value.clone()).expect_err("invalid overrides rejected");
    assert_eq!(error.code(), "validation_failed", "{value}");
    let message = error.message();
    assert!(message.contains(token), "names {token}: {message}");
}

#[test]
fn overrides_absent_null_and_empty_mean_no_overrides() {
    for body in [
        json!({"pattern_id": 1}),
        json!({"pattern_id": 1, "overrides": null}),
    ] {
        let OperationRequest::RegeneratePattern {
            overrides, freeze, ..
        } = parse(body.clone()).expect("no overrides")
        else {
            panic!("expected regenerate request");
        };
        assert_eq!(overrides, None, "{body}");
        assert!(freeze.is_empty(), "{body}");
    }
    let OperationRequest::RegeneratePattern { overrides, .. } =
        parse(json!({"pattern_id": 1, "overrides": {}})).expect("empty overrides")
    else {
        panic!("expected regenerate request");
    };
    assert_eq!(overrides, None);
}

#[test]
fn overrides_parse_every_generator_setting_layout_and_distinct_row_choice() {
    let OperationRequest::RegeneratePattern {
        overrides, freeze, ..
    } = parse(json!({
        "pattern_id": 1,
        "overrides": {
            "bass": 5,
            "drums": 6,
            "bass_quantize": 13,
            "melo_tone": 12,
            "sub_tone": 11,
            "melo_lowest_note": 30,
            "melo_density": 4,
            "melo_use16": false,
            "transpose": -3,
            "layout": {"sub": true, "drums": true, "reverb": false},
            "bass_row": "final",
            "drums_row": "basic",
        },
        "freeze": ["melody", 3, "timing"],
    }))
    .expect("full valid payload")
    else {
        panic!("expected regenerate request");
    };
    assert_eq!(
        overrides,
        Some(RegenOverrides {
            bass: Some(5),
            drums: Some(6),
            bass_quantize: Some(13),
            melo_tone: Some(12),
            sub_tone: Some(11),
            melo_lowest_note: Some(30),
            melo_density: Some(4),
            melo_use16: Some(false),
            transpose: Some(-3),
            layout: Some(Layout::SUB_DRUMS),
            bass_row: Some(RowChoice::Final),
            drums_row: Some(RowChoice::Basic),
        })
    );
    assert_eq!(
        freeze,
        vec![
            FreezeToken::Lane(Lane::Melody),
            FreezeToken::Channel(3),
            FreezeToken::Timing,
        ]
    );
}

#[test]
fn legacy_three_key_overrides_parse_partially_and_optionally() {
    let OperationRequest::RegeneratePattern { overrides, .. } = parse(json!({
        "pattern_id": 1,
        "overrides": {"melo_density": 4, "melo_use16": false, "melo_lowest_note": 30},
    }))
    .expect("legacy payload") else {
        panic!("expected regenerate request");
    };
    assert_eq!(
        overrides,
        Some(RegenOverrides {
            melo_density: Some(4),
            melo_use16: Some(false),
            melo_lowest_note: Some(30),
            ..RegenOverrides::default()
        })
    );

    let OperationRequest::RegeneratePattern { overrides, .. } = parse(json!({
        "pattern_id": 1,
        "overrides": {"melo_density": 2},
    }))
    .expect("single melody key") else {
        panic!("expected regenerate request");
    };
    assert_eq!(
        overrides,
        Some(RegenOverrides {
            melo_density: Some(2),
            ..RegenOverrides::default()
        }),
        "omitted legacy keys now fall back to the baseline"
    );
}

#[test]
fn overrides_reject_unknown_excluded_null_and_wrong_typed_fields_naming_the_field() {
    for key in [
        "seed",
        "chord",
        "entries",
        "preset",
        "share_identical",
        "speed",
        "meter",
        "step",
        "bass_final_bar",
        "drums_final_bar",
        "bogus",
    ] {
        assert_override_rejected(json!({key: 1}), &format!("overrides.{key}"));
    }
    for (value, token) in [
        (json!({"melo_density": null}), "overrides.melo_density"),
        (json!({"bass": null}), "overrides.bass"),
        (json!({"layout": null}), "overrides.layout"),
        (json!({"bass": "4"}), "overrides.bass"),
        (json!({"bass": -1}), "overrides.bass"),
        (json!({"drums": 1.5}), "overrides.drums"),
        (json!({"melo_use16": 1}), "overrides.melo_use16"),
        (json!({"melo_use16": "true"}), "overrides.melo_use16"),
        (json!({"bass_quantize": "14"}), "overrides.bass_quantize"),
        (
            json!({"melo_lowest_note": 1.0}),
            "overrides.melo_lowest_note",
        ),
        (json!({"transpose": 1.0}), "overrides.transpose"),
        (json!({"transpose": "1"}), "overrides.transpose"),
        (json!({"bass_row": 1}), "overrides.bass_row"),
        (json!({"bass_row": "Final"}), "overrides.bass_row"),
        (json!({"drums_row": "basic row"}), "overrides.drums_row"),
        (json!({"bass_row": null}), "overrides.bass_row"),
        (json!({"layout": true}), "overrides.layout"),
        (json!({"layout": []}), "overrides.layout"),
    ] {
        assert_override_rejected(value, token);
    }
}

#[test]
fn overrides_reject_ranges_illegal_and_incomplete_layouts_naming_the_field() {
    for (value, token) in [
        (json!({"bass_quantize": 11}), "overrides.bass_quantize"),
        (json!({"bass_quantize": 16}), "overrides.bass_quantize"),
        (
            json!({"melo_lowest_note": 27}),
            "overrides.melo_lowest_note",
        ),
        (
            json!({"melo_lowest_note": 34}),
            "overrides.melo_lowest_note",
        ),
        (json!({"melo_density": 1}), "overrides.melo_density"),
        (json!({"melo_density": 7}), "overrides.melo_density"),
        (json!({"transpose": -6}), "overrides.transpose"),
        (json!({"transpose": 7}), "overrides.transpose"),
        (json!({"transpose": 1000}), "overrides.transpose"),
        (
            json!({"layout": {"sub": true, "drums": false, "reverb": true}}),
            "overrides.layout",
        ),
        (
            json!({"layout": {"sub": true, "drums": true, "reverb": true}}),
            "overrides.layout",
        ),
        (
            json!({"layout": {"sub": true, "drums": true}}),
            "overrides.layout.reverb",
        ),
        (json!({"layout": {"sub": true}}), "overrides.layout.drums"),
        (
            json!({"layout": {"sub": "yes", "drums": true, "reverb": false}}),
            "overrides.layout.sub",
        ),
        (
            json!({"layout": {"sub": true, "drums": true, "reverb": false, "bass": true}}),
            "overrides.layout.bass",
        ),
        (
            json!({"layout": {"sub": true, "drums": true, "reverb": false, "extra": true}}),
            "overrides.layout.extra",
        ),
    ] {
        assert_override_rejected(value, token);
    }
}

#[test]
fn wire_duplicate_freeze_alias_rejects_naming_freeze_and_leaves_song_untouched() {
    let mut server = started_app();
    let id = server.pattern_id;
    let before = server.app.song.clone();
    let response = post(
        &mut server,
        "regenerate_pattern",
        json!({"pattern_id": id, "dry_run": true, "freeze": ["melody", 1]}),
    );
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");
    assert!(
        response.json()["error"]["message"]
            .as_str()
            .expect("message")
            .contains("freeze"),
        "{response:?}"
    );
    assert_eq!(server.app.song, before);
    assert!(server.app.undo.is_empty() && !server.app.dirty);
}

#[test]
fn freeze_parses_absent_null_empty_and_mixed_selector_types() {
    for body in [
        json!({"pattern_id": 1}),
        json!({"pattern_id": 1, "freeze": null}),
        json!({"pattern_id": 1, "freeze": []}),
    ] {
        let OperationRequest::RegeneratePattern { freeze, .. } =
            parse(body.clone()).expect("nothing frozen")
        else {
            panic!("expected regenerate request");
        };
        assert!(freeze.is_empty(), "{body}");
    }
    let OperationRequest::RegeneratePattern { freeze, .. } = parse(json!({
        "pattern_id": 1,
        "freeze": ["bass", 1, "timing", 4, "reverb"],
    }))
    .expect("mixed freeze selectors") else {
        panic!("expected regenerate request");
    };
    assert_eq!(
        freeze,
        vec![
            FreezeToken::Lane(Lane::Bass),
            FreezeToken::Channel(1),
            FreezeToken::Timing,
            FreezeToken::Channel(4),
            FreezeToken::Lane(Lane::Reverb),
        ]
    );
}

#[test]
fn freeze_rejects_non_array_wrong_types_out_of_range_and_unknown_tokens_naming_freeze() {
    for body in [
        json!({"pattern_id": 1, "freeze": "melody"}),
        json!({"pattern_id": 1, "freeze": 3}),
        json!({"pattern_id": 1, "freeze": {}}),
        json!({"pattern_id": 1, "freeze": true}),
    ] {
        let error = parse(body.clone()).expect_err("non-array freeze rejected");
        assert_eq!(error.code(), "validation_failed", "{body}");
        assert!(
            error.message().contains("freeze"),
            "names freeze: {}",
            error.message()
        );
    }
    for item in [
        json!("3"),
        json!(1.0),
        json!(true),
        json!(null),
        json!({}),
        json!([]),
        json!("Melody"),
        json!("layout"),
        json!("controls"),
    ] {
        let body = json!({"pattern_id": 1, "freeze": [item]});
        let error = parse(body.clone()).expect_err("bad freeze item rejected");
        assert_eq!(error.code(), "validation_failed", "{body}");
        assert!(
            error.message().contains("freeze"),
            "names freeze: {}",
            error.message()
        );
    }
    for item in [json!(0), json!(5), json!(-1), json!(999)] {
        let body = json!({"pattern_id": 1, "freeze": [item]});
        let error = parse(body.clone()).expect_err("out-of-range channel rejected");
        assert_eq!(error.code(), "validation_failed", "{body}");
        assert!(
            error.message().contains("freeze"),
            "names freeze: {}",
            error.message()
        );
    }
}
