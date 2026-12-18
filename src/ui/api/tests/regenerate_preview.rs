//! `regenerate_pattern` explicit seed and dry-run preview over the
//! existing parse and wire seams.

use serde_json::{Value, json};

use super::library_generator::{ok_result, post};
use super::started_app;
use crate::ui::api::ApiRejection;
use crate::ui::api::parse::parse_operation;
use crate::ui::operations::{OperationRequest, RegenOverrides};

fn parse(body: Value) -> Result<OperationRequest, ApiRejection> {
    parse_operation("regenerate_pattern", &body)
}

#[test]
fn regenerate_parses_seed_dry_run_and_overrides_without_collapsing_nulls() {
    let overrides = RegenOverrides {
        melo_density: Some(4),
        melo_use16: Some(false),
        melo_lowest_note: Some(30),
        ..RegenOverrides::default()
    };
    assert_eq!(
        parse(json!({
            "pattern_id": 1,
            "seed": 42,
            "dry_run": true,
            "overrides": {"melo_density": 4, "melo_use16": false, "melo_lowest_note": 30},
        }))
        .expect("valid explicit seed and dry run"),
        OperationRequest::RegeneratePattern {
            pattern_id: 1,
            keep_seed: false,
            seed: Some(42),
            dry_run: true,
            overrides: Some(overrides),
            freeze: Vec::new(),
        }
    );
    assert_eq!(
        parse(json!({
            "pattern_id": 1,
            "seed": null,
            "keep_seed": true,
            "dry_run": null,
        }))
        .expect("null seed and dry_run keep derived behavior"),
        OperationRequest::RegeneratePattern {
            pattern_id: 1,
            keep_seed: true,
            seed: None,
            dry_run: false,
            overrides: None,
            freeze: Vec::new(),
        }
    );
    assert_eq!(
        parse(json!({"pattern_id": 1, "seed": null, "keep_seed": null}))
            .expect("null seed with null keep_seed accepted"),
        OperationRequest::RegeneratePattern {
            pattern_id: 1,
            keep_seed: false,
            seed: None,
            dry_run: false,
            overrides: None,
            freeze: Vec::new(),
        }
    );
    let max = parse(
        serde_json::from_str::<Value>(r#"{"pattern_id": 1, "seed": 18446744073709551615}"#)
            .expect("json"),
    )
    .expect("u64 max seed accepted");
    let OperationRequest::RegeneratePattern { seed, .. } = max else {
        panic!("expected regenerate request");
    };
    assert_eq!(seed, Some(u64::MAX));
}

#[test]
fn regenerate_rejects_seed_conflicts_and_malformed_fields_naming_the_field() {
    for body in [
        json!({"pattern_id": 1, "seed": 42, "keep_seed": true}),
        json!({"pattern_id": 1, "seed": 42, "keep_seed": false}),
    ] {
        let error = parse(body.clone()).expect_err("seed conflict rejected");
        assert_eq!(error.code(), "validation_failed", "{body}");
        let message = error.message();
        assert!(message.contains("seed"), "names seed: {message}");
        assert!(message.contains("keep_seed"), "names keep_seed: {message}");
    }
    for raw in [
        r#"{"pattern_id": 1, "seed": -1}"#,
        r#"{"pattern_id": 1, "seed": 1.5}"#,
        r#"{"pattern_id": 1, "seed": true}"#,
        r#"{"pattern_id": 1, "seed": "42"}"#,
        r#"{"pattern_id": 1, "seed": 18446744073709551616}"#,
    ] {
        let body: Value = serde_json::from_str(raw).expect("json");
        let error = parse(body).expect_err("malformed seed rejected");
        assert_eq!(error.code(), "validation_failed", "{raw}");
        assert!(
            error.message().contains("seed"),
            "names seed: {}",
            error.message()
        );
    }
    for body in [
        json!({"pattern_id": 1, "dry_run": 1}),
        json!({"pattern_id": 1, "dry_run": "true"}),
    ] {
        let error = parse(body.clone()).expect_err("malformed dry_run rejected");
        assert_eq!(error.code(), "validation_failed", "{body}");
        assert!(
            error.message().contains("dry_run"),
            "names dry_run: {}",
            error.message()
        );
    }
}

#[test]
fn regenerate_preview_and_commit_shapes_over_the_wire() {
    let mut server = started_app();
    let id = server.pattern_id;
    let name = super::pattern_name(&server, id);
    let song_before = server.app.song.clone();

    let preview = ok_result(&post(
        &mut server,
        "regenerate_pattern",
        json!({"pattern_id": id, "seed": 77, "dry_run": true}),
    ));
    let mut keys: Vec<&str> = preview
        .as_object()
        .expect("preview object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "candidate",
            "changed",
            "dry_run",
            "name",
            "pattern_id",
            "seed"
        ]
    );
    assert_eq!(preview["pattern_id"], json!(id));
    assert_eq!(preview["name"], json!(name));
    assert_eq!(preview["seed"], json!(77));
    assert_eq!(preview["dry_run"], json!(true));
    assert_eq!(preview["changed"], json!(false));
    assert!(preview.get("summary").is_none(), "{preview}");
    let candidate = preview["candidate"].as_object().expect("candidate");
    let mut candidate_keys: Vec<&str> = candidate.keys().map(String::as_str).collect();
    candidate_keys.sort_unstable();
    assert_eq!(
        candidate_keys,
        [
            "bass_onsets",
            "drum_onsets",
            "melody_onsets",
            "melody_pitches",
            "sub_onsets",
            "warnings"
        ]
    );
    for lane in ["bass_onsets", "sub_onsets", "drum_onsets"] {
        assert!(
            candidate[lane].is_u64(),
            "{lane} is always present: {candidate:?}"
        );
    }
    assert_eq!(
        server.app.song, song_before,
        "dry run leaves the live song untouched"
    );
    assert!(server.app.undo.is_empty() && !server.app.dirty);

    let commit = ok_result(&post(
        &mut server,
        "regenerate_pattern",
        json!({"pattern_id": id, "seed": 77}),
    ));
    let mut keys: Vec<&str> = commit
        .as_object()
        .expect("commit object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "candidate",
            "keep_seed",
            "name",
            "pattern_id",
            "seed",
            "summary",
            "warnings"
        ]
    );
    assert_eq!(commit["pattern_id"], json!(id));
    assert_eq!(commit["name"], json!(name));
    assert_eq!(commit["seed"], json!(77));
    assert_eq!(commit["keep_seed"], json!(false));
    assert_eq!(
        commit["summary"],
        json!(format!("Regenerated pattern \"{name}\""))
    );
    assert_eq!(commit["warnings"], preview["candidate"]["warnings"]);
    assert_eq!(
        commit["candidate"], preview["candidate"],
        "the commit echoes the candidate the preview promised"
    );
    assert_eq!(
        server
            .app
            .song
            .as_ref()
            .expect("song")
            .pattern(id)
            .expect("pattern")
            .origin
            .as_ref()
            .expect("origin")
            .seed,
        77
    );
    assert_eq!(server.app.undo.len(), 1);
    assert!(server.app.dirty);

    let before = server.app.song.clone();
    for body in [
        json!({"pattern_id": id, "seed": 42, "keep_seed": false}),
        json!({"pattern_id": id, "seed": "42"}),
        json!({"pattern_id": id, "dry_run": 1}),
    ] {
        let response = post(&mut server, "regenerate_pattern", body.clone());
        assert_eq!(response.status, 400, "{body}: {response:?}");
        assert_eq!(response.error_code(), "validation_failed", "{body}");
    }
    assert_eq!(server.app.song, before, "rejected payloads changed nothing");
    assert_eq!(server.app.undo.len(), 1);
}
