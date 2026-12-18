//! `regenerate_arrangement_slot` parse and apply_ops upfront-parse seams:
//! slot validation and the shared payload grammar.

use serde_json::{Value, json};

use crate::generator::FreezeToken;
use crate::model::layout::Layout;
use crate::model::song::RowChoice;
use crate::model::step::Lane;
use crate::ui::api::ApiRejection;
use crate::ui::api::parse::parse_operation;
use crate::ui::operations::{OperationRequest, RegenOverrides};

fn parse(body: Value) -> Result<OperationRequest, ApiRejection> {
    parse_operation("regenerate_arrangement_slot", &body)
}

#[test]
fn slot_parses_the_shared_payload_and_requires_slot() {
    let overrides = RegenOverrides {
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
    };
    assert_eq!(
        parse(json!({
            "slot": 2,
            "seed": 42,
            "dry_run": true,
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
        .expect("valid slot payload"),
        OperationRequest::RegenerateArrangementSlot {
            slot: 2,
            keep_seed: false,
            seed: Some(42),
            dry_run: true,
            overrides: Some(overrides),
            freeze: vec![
                FreezeToken::Lane(Lane::Melody),
                FreezeToken::Channel(3),
                FreezeToken::Timing,
            ],
        }
    );
    assert_eq!(
        parse(json!({
            "slot": 0,
            "seed": null,
            "keep_seed": null,
            "dry_run": null,
            "overrides": null,
            "freeze": null,
        }))
        .expect("null optional fields"),
        OperationRequest::RegenerateArrangementSlot {
            slot: 0,
            keep_seed: false,
            seed: None,
            dry_run: false,
            overrides: None,
            freeze: Vec::new(),
        }
    );
    for body in [
        json!({}),
        json!({"slot": null}),
        json!({"slot": "0"}),
        json!({"slot": -1}),
        json!({"slot": 1.5}),
        json!({"slot": true}),
    ] {
        let error = parse(body.clone()).expect_err("slot required");
        assert_eq!(error.code(), "validation_failed", "{body}");
        assert!(
            error.message().contains("slot"),
            "names slot: {}",
            error.message()
        );
    }
}

#[test]
fn slot_reuses_seed_conflict_and_shared_payload_validation_grammar() {
    for body in [
        json!({"slot": 0, "seed": 42, "keep_seed": true}),
        json!({"slot": 0, "seed": 42, "keep_seed": false}),
    ] {
        let error = parse(body.clone()).expect_err("seed conflict rejected");
        assert_eq!(error.code(), "validation_failed", "{body}");
        let message = error.message();
        assert!(message.contains("seed"), "names seed: {message}");
        assert!(message.contains("keep_seed"), "names keep_seed: {message}");
    }
    for raw in [
        r#"{"slot": 0, "seed": -1}"#,
        r#"{"slot": 0, "seed": 1.5}"#,
        r#"{"slot": 0, "seed": true}"#,
        r#"{"slot": 0, "seed": "42"}"#,
        r#"{"slot": 0, "seed": 18446744073709551616}"#,
    ] {
        let body: Value = serde_json::from_str(raw).expect("json");
        let error = parse(body).expect_err("malformed seed rejected");
        assert_eq!(error.code(), "validation_failed", "{raw}");
        assert!(error.message().contains("seed"), "{}", error.message());
    }
    for body in [
        json!({"slot": 0, "dry_run": 1}),
        json!({"slot": 0, "dry_run": "true"}),
    ] {
        let error = parse(body.clone()).expect_err("malformed dry_run rejected");
        assert_eq!(error.code(), "validation_failed", "{body}");
        assert!(error.message().contains("dry_run"), "{}", error.message());
    }
    for (overrides, token) in [
        (json!({"bogus": 1}), "overrides.bogus"),
        (json!({"seed": 1}), "overrides.seed"),
        (json!({"melo_density": null}), "overrides.melo_density"),
        (json!({"melo_density": 1}), "overrides.melo_density"),
        (json!({"bass": "4"}), "overrides.bass"),
        (
            json!({"layout": {"sub": true, "drums": true}}),
            "overrides.layout.reverb",
        ),
        (
            json!({"layout": {"sub": true, "drums": true, "reverb": true}}),
            "overrides.layout",
        ),
        (json!({"drums_row": "first"}), "overrides.drums_row"),
    ] {
        let body = json!({"slot": 0, "overrides": overrides});
        let error = parse(body.clone()).expect_err("invalid overrides rejected");
        assert_eq!(error.code(), "validation_failed", "{body}");
        assert!(error.message().contains(token), "{}", error.message());
    }
    for freeze in [
        json!("melody"),
        json!([3.5]),
        json!([null]),
        json!(["3"]),
        json!(["controls"]),
        json!([0]),
        json!([5]),
        json!([-1]),
    ] {
        let body = json!({"slot": 0, "freeze": freeze});
        let error = parse(body.clone()).expect_err("invalid freeze rejected");
        assert_eq!(error.code(), "validation_failed", "{body}");
        assert!(error.message().contains("freeze"), "{}", error.message());
    }
}

#[test]
fn apply_ops_parses_slot_operations_upfront() {
    let parsed = parse_operation(
        "apply_ops",
        &json!({
            "ops": [{
                "op": "regenerate_arrangement_slot",
                "payload": {"slot": 0, "seed": 42},
            }],
        }),
    )
    .expect("slot op allowed in batch parse");
    let OperationRequest::ApplyOps { ops } = parsed else {
        panic!("expected apply_ops");
    };
    assert!(matches!(
        &ops[0],
        OperationRequest::RegenerateArrangementSlot {
            slot: 0,
            seed: Some(42),
            ..
        }
    ));
    let error = parse_operation(
        "apply_ops",
        &json!({
            "ops": [
                {"op": "regenerate_arrangement_slot", "payload": {"slot": 0}},
                {"op": "regenerate_arrangement_slot", "payload": {}},
            ],
        }),
    )
    .expect_err("second payload fails up front");
    assert_eq!(error.code(), "validation_failed");
    assert!(
        error
            .message()
            .contains("op 1 (regenerate_arrangement_slot)"),
        "{}",
        error.message()
    );
    assert!(error.message().contains("slot"), "{}", error.message());
}
