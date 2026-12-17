//! API undo/redo (`undo`/`redo`, ticket 06) over real TLS: exact success
//! results, explicit empty-stack and playing refusals, and the uniform
//! empty-object payload contract.

use serde_json::json;

use super::{HttpResponse, StartedApp, exchange, reference_pattern, started_app};

fn post(server: &mut StartedApp, operation: &str, body: serde_json::Value) -> HttpResponse {
    let request = super::TestRequest::post(&server.endpoint, operation, body.to_string());
    exchange(server, &request.render())
}

fn ok_result(response: &HttpResponse) -> serde_json::Value {
    assert_eq!(response.status, 200, "{response:?}");
    let body = response.json();
    assert_eq!(body["ok"], true);
    body["result"].clone()
}

fn assert_refused(response: &HttpResponse, needle: &str) {
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.json()["ok"], false);
    assert_eq!(response.error_code(), "validation_failed");
    let body = response.json();
    let message = body["error"]["message"].as_str().expect("error message");
    assert!(
        message.contains(needle),
        "refusal names {needle:?}: {message}"
    );
}

fn title(server: &StartedApp) -> String {
    server
        .app
        .song
        .as_ref()
        .expect("song")
        .metadata
        .title
        .clone()
}

fn set_title(server: &mut StartedApp, value: &str) {
    let result = ok_result(&post(
        server,
        "set_song_metadata",
        json!({ "title": value }),
    ));
    assert_eq!(result["summary"], "Updated song metadata");
}

#[test]
fn undo_redo_round_trip_over_the_wire_with_exact_results() {
    let mut server = started_app();
    set_title(&mut server, "Wire Title");
    let mutated = server.app.song.clone();

    let result = ok_result(&post(&mut server, "undo", json!({})));
    assert_eq!(
        result,
        json!({ "changed": true, "summary": "Undid last operation" })
    );
    assert_eq!(title(&server), "", "undo restored the prior document");

    // Extra fields are ignored, exactly like the playback precedents.
    let result = ok_result(&post(&mut server, "redo", json!({ "ignored": 1 })));
    assert_eq!(
        result,
        json!({ "changed": true, "summary": "Redid operation" })
    );
    assert_eq!(
        server.app.song, mutated,
        "redo reapplies the undone document verbatim"
    );

    // The redo stack is now exhausted: a second redo refuses explicitly.
    let response = post(&mut server, "redo", json!({}));
    assert_refused(&response, "nothing to redo");
    assert_eq!(server.app.song, mutated, "the refusal changed nothing");
}

#[test]
fn empty_stacks_refuse_explicitly_over_the_wire() {
    let mut server = started_app();
    let before = server.app.song.clone();

    let response = post(&mut server, "undo", json!({}));
    assert_refused(&response, "nothing to undo");

    let response = post(&mut server, "redo", json!({}));
    assert_refused(&response, "nothing to redo");

    assert_eq!(server.app.song, before, "the refusals changed nothing");
    assert!(!server.app.dirty, "the refusals never mark dirty");
}

#[test]
fn playing_refusal_over_the_wire_leaves_the_document_untouched() {
    let mut server = started_app();
    set_title(&mut server, "Wire Title");
    reference_pattern(&mut server);
    ok_result(&post(&mut server, "start_song_playback", json!({})));

    let response = post(&mut server, "undo", json!({}));
    assert_refused(&response, "playback");
    assert_eq!(title(&server), "Wire Title", "the undo never happened");
    assert_eq!(
        server.app.undo.len(),
        1,
        "the snapshot survives the refusal"
    );

    ok_result(&post(&mut server, "stop_playback", json!({})));
    let result = ok_result(&post(&mut server, "undo", json!({})));
    assert_eq!(result["summary"], "Undid last operation");
    assert_eq!(title(&server), "");
}

#[test]
fn non_object_payloads_are_refused_over_the_wire() {
    let mut server = started_app();
    set_title(&mut server, "Wire Title");

    for operation in ["undo", "redo"] {
        let response = post(&mut server, operation, json!([1, 2, 3]));
        assert_eq!(response.status, 400, "{operation}: {response:?}");
        assert_eq!(response.error_code(), "validation_failed");
    }
    assert_eq!(
        title(&server),
        "Wire Title",
        "refused payloads executed nothing"
    );
    assert_eq!(server.app.undo.len(), 1);
}
