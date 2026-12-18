//! `apply_ops` over the wire: up-front parse/class rejections with 0-based
//! index messages, the committed result shape, and failure codes.

use serde_json::json;

use super::{HttpResponse, StartedApp, TestRequest, exchange, reference_pattern, started_app};

fn post(server: &mut StartedApp, body: serde_json::Value) -> HttpResponse {
    let request = TestRequest::post(&server.endpoint, "apply_ops", body.to_string());
    exchange(server, &request.render())
}

fn ok_result(response: &HttpResponse) -> serde_json::Value {
    assert_eq!(response.status, 200, "{response:?}");
    let body = response.json();
    assert_eq!(body["ok"], true);
    body["result"].clone()
}

#[test]
fn parse_and_class_failures_reject_every_entry_before_execution() {
    let mut server = started_app();
    let before = server.app.song.clone();
    let pattern_before = super::pattern_name(&server, server.pattern_id);
    let id = server.pattern_id;

    let cases = [
        (
            json!([]),
            "apply_ops requires a JSON object body".to_owned(),
        ),
        (json!({}), "ops is required (array)".to_owned()),
        (json!({ "ops": [] }), "ops must not be empty".to_owned()),
        (
            json!({ "ops": { "op": "undo" } }),
            "ops must be an array".to_owned(),
        ),
        (
            json!({ "ops": [1] }),
            "op 0: entry must be an object".to_owned(),
        ),
        (json!({ "ops": [{}] }), "op 0: op is required".to_owned()),
        (
            json!({ "ops": [{ "op": 7 }] }),
            "op 0: op must be a string".to_owned(),
        ),
        (
            json!({ "ops": [{ "op": "get_song" }] }),
            "op 0 (get_song): read operations are not allowed in apply_ops".to_owned(),
        ),
        (
            json!({ "ops": [{ "op": "start_song_playback" }] }),
            "op 0 (start_song_playback): app-state operations are not allowed in apply_ops"
                .to_owned(),
        ),
        (
            json!({ "ops": [{ "op": "save_song" }] }),
            "op 0 (save_song): file operations are not allowed in apply_ops".to_owned(),
        ),
        (
            json!({ "ops": [{ "op": "undo" }] }),
            "op 0 (undo): undo cannot run inside apply_ops".to_owned(),
        ),
        (
            json!({ "ops": [{ "op": "redo" }] }),
            "op 0 (redo): redo cannot run inside apply_ops".to_owned(),
        ),
        (
            json!({
                "ops": [{
                    "op": "apply_ops",
                    "payload": { "ops": [{ "op": "set_song_metadata" }] },
                }],
            }),
            "op 0 (apply_ops): apply_ops cannot be nested".to_owned(),
        ),
        (
            json!({ "ops": [{ "op": "not_a_real_op" }] }),
            "op 0 (not_a_real_op): unknown operation \"not_a_real_op\"".to_owned(),
        ),
        (
            json!({ "ops": [{ "op": "rename_pattern", "payload": { "pattern_id": 1 } }] }),
            "op 0 (rename_pattern): name is required".to_owned(),
        ),
        (
            json!({
                "ops": [
                    { "op": "rename_pattern", "payload": { "pattern_id": id, "name": "Lead" } },
                    { "op": "save_song" },
                ],
            }),
            "op 1 (save_song): file operations are not allowed in apply_ops".to_owned(),
        ),
    ];
    for (body, message) in cases {
        let response = post(&mut server, body.clone());
        assert_eq!(response.status, 400, "{body} -> {response:?}");
        assert_eq!(response.json()["ok"], false);
        assert_eq!(response.error_code(), "validation_failed");
        assert_eq!(
            response.json()["error"]["message"].as_str(),
            Some(message.as_str()),
            "{body}"
        );
        assert_eq!(server.app.song, before, "{body} executed nothing");
        assert!(server.app.undo.is_empty(), "{body} took no snapshot");
        assert_eq!(super::pattern_name(&server, id), pattern_before);
    }
}

#[test]
fn success_commits_one_snapshot_and_returns_per_entry_results() {
    let mut server = started_app();
    let id = server.pattern_id;
    let result = ok_result(&post(
        &mut server,
        json!({
            "ops": [
                { "op": "rename_pattern", "payload": { "pattern_id": id, "name": "Lead" } },
                { "op": "set_play_range", "payload": { "play_start": 0, "play_end": 0 } },
            ],
        }),
    ));

    assert_eq!(result["applied"], 2);
    assert_eq!(result["summary"], "Applied 2 operations");
    let results = result["results"].as_array().expect("results array");
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["name"], "Lead");
    assert_eq!(results[0]["changed"], true);
    assert_eq!(results[0]["summary"], "Renamed pattern \"Lead\"");
    // The play range did not change: the inner result keeps its own shape.
    assert_eq!(results[1]["changed"], false);
    assert_eq!(results[1]["summary"], serde_json::Value::Null);

    assert_eq!(server.app.undo.len(), 1, "exactly one snapshot");
    assert!(server.app.dirty);
    assert_eq!(super::pattern_name(&server, id), "Lead");
}

#[test]
fn single_entry_batch_reports_the_singular_summary() {
    let mut server = started_app();
    let id = server.pattern_id;
    let result = ok_result(&post(
        &mut server,
        json!({
            "ops": [
                { "op": "rename_pattern", "payload": { "pattern_id": id, "name": "Lead" } },
            ],
        }),
    ));
    assert_eq!(result["applied"], 1);
    assert_eq!(result["summary"], "Applied 1 operation");
    assert_eq!(result["results"].as_array().expect("results").len(), 1);
}

#[test]
fn unchanged_batch_takes_no_snapshot_and_keeps_dirty_clear() {
    let mut server = started_app();
    let id = server.pattern_id;
    let name = super::pattern_name(&server, id);
    let result = ok_result(&post(
        &mut server,
        json!({
            "ops": [
                { "op": "rename_pattern", "payload": { "pattern_id": id, "name": name } },
                { "op": "set_play_range", "payload": { "play_start": 0, "play_end": 0 } },
                { "op": "reset_play_range" },
            ],
        }),
    ));
    assert_eq!(result["applied"], 3);
    assert_eq!(result["results"][0]["changed"], false);
    assert_eq!(result["results"][1]["changed"], false);
    assert_eq!(result["results"][2]["changed"], false);
    assert_eq!(result["results"][1]["summary"], serde_json::Value::Null);
    assert_eq!(result["results"][2]["summary"], serde_json::Value::Null);
    assert!(
        server.app.undo.is_empty(),
        "no snapshot for an unchanged song"
    );
    assert!(!server.app.dirty, "dirty flag untouched");
}

#[test]
fn execution_failure_keeps_the_original_code_and_names_the_entry() {
    let mut server = started_app();
    reference_pattern(&mut server);
    let id = server.pattern_id;
    let before = server.app.song.clone();

    let response = post(
        &mut server,
        json!({
            "ops": [
                { "op": "rename_pattern", "payload": { "pattern_id": id, "name": "Lead" } },
                { "op": "delete_pattern", "payload": { "pattern_id": id } },
            ],
        }),
    );
    assert_eq!(response.status, 409, "{response:?}");
    assert_eq!(response.error_code(), "confirmation_needed");
    assert_eq!(
        response.json()["error"]["message"].as_str(),
        Some(
            format!(
                "op 1 (delete_pattern) failed: pattern \"Lead\" is used by 2 arrangement slot(s)"
            )
            .as_str()
        )
    );
    assert_eq!(server.app.song, before, "the failed batch left no trace");
    assert!(server.app.undo.is_empty());
    assert!(!server.app.dirty);
}

#[test]
fn batch_without_an_open_song_answers_not_found() {
    let mut server = started_app();
    server.app.song = None;
    let response = post(
        &mut server,
        json!({
            "ops": [{ "op": "set_song_metadata", "payload": { "title": "Anthem" } }],
        }),
    );
    assert_eq!(response.status, 404, "{response:?}");
    assert_eq!(response.error_code(), "not_found");
    assert_eq!(
        response.json()["error"]["message"].as_str(),
        Some("not found: open song")
    );
}

#[test]
fn configure_then_generate_uses_the_entry_stored_block_and_rolls_back_cleanly() {
    let mut server = started_app();
    let mut configured = server.app.song.as_ref().expect("song").generator.clone();
    configured.seed = 42;

    let result = ok_result(&post(
        &mut server,
        json!({
            "ops": [
                { "op": "update_generator", "payload": { "seed": 42 } },
                { "op": "generate_song", "payload": { "confirm": true } },
            ],
        }),
    ));
    assert_eq!(result["applied"], 2);
    assert_eq!(result["results"][1]["summary"], "Generated song");
    // The generation read the block the first entry stored.
    let song = server.app.song.as_ref().expect("song");
    assert_eq!(song.generator.seed, 42);
    let expected = crate::generator::generate_song(
        &configured,
        &server.app.song.as_ref().expect("song").libraries.clone(),
    )
    .expect("pure generation");
    assert_eq!(song.patterns, expected.patterns);
    assert_eq!(song.arrangement, expected.arrangement);
    assert_eq!(server.app.undo.len(), 1, "one batch snapshot");
    assert!(server.app.dirty);

    // A later failing entry rolls the whole sequence back: the
    // pre-batch song (including its generator block), no new snapshot
    // and no new dirty mark.
    let second_before = server.app.song.clone();
    let snapshots_before = server.app.undo.len();
    let response = post(
        &mut server,
        json!({
            "ops": [
                { "op": "update_generator", "payload": { "seed": 42 } },
                { "op": "generate_song", "payload": { "confirm": true } },
                { "op": "rename_pattern", "payload": { "pattern_id": 9999, "name": "Lead" } },
            ],
        }),
    );
    assert_eq!(response.status, 404, "{response:?}");
    assert_eq!(response.error_code(), "not_found");
    assert_eq!(
        response.json()["error"]["message"].as_str(),
        Some("op 2 (rename_pattern) failed: not found: pattern 9999"),
        "{response:?}"
    );
    // The baseline is the post-first-batch song; the failed batch
    // must have left it exactly as it was.
    let after = server.app.song.as_ref().expect("song").clone();
    let baseline = second_before.as_ref().expect("song");
    assert_eq!(after.generator, baseline.generator, "generator untouched");
    assert_eq!(after.patterns, baseline.patterns, "pool untouched");
    assert_eq!(
        after.arrangement, baseline.arrangement,
        "arrangement untouched"
    );
    assert_eq!(after.metadata, baseline.metadata, "metadata untouched");
    assert_eq!(server.app.undo.len(), snapshots_before, "no new snapshot");
    assert!(server.app.dirty, "dirty flag unchanged by the failed batch");
}
