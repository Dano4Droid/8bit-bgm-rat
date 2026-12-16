//! The generated operation reference: pure text, listing exactly the
//! implemented operations and nothing ticket 04+ has not migrated yet.

use serde_json::json;

use super::TestRequest;
use crate::ui::api::dispatch::parse_operation;
use crate::ui::api::{ApiRejection, operation_names, operation_reference};

#[test]
fn reference_lists_every_implemented_operation_and_the_envelope() {
    let text = operation_reference();
    for name in [
        "list_songs",
        "rename_pattern",
        "delete_pattern",
        "new_song",
        "open_song",
        "save_song",
        "save_song_as",
        "rename_song",
        "delete_song",
    ] {
        assert!(text.contains(name), "reference names {name}:\n{text}");
    }
    for needle in [
        "BGMRAT_API_URL",
        "BGMRAT_API_TOKEN",
        "BGMRAT_API_CACERT",
        "--cacert",
        "Authorization: Bearer",
        "\"ok\": true",
        "\"ok\": false",
        "confirmation_needed",
        "validation_failed",
        "not_found",
        "forbidden",
        "unknown_operation",
        "payload_too_large",
        "Connection: close",
        "1048576",
    ] {
        assert!(text.contains(needle), "reference contains {needle}");
    }
    // Later tickets own these; the reference must not invent them.
    for unimplemented in ["generate_song", "toggle_playback", "export_song"] {
        assert!(
            !text.contains(unimplemented),
            "reference must not mention unimplemented {unimplemented}"
        );
    }
}

#[test]
fn reference_operation_table_matches_the_dispatchable_set() {
    assert_eq!(
        operation_names(),
        vec![
            "list_songs",
            "rename_pattern",
            "new_song",
            "open_song",
            "save_song",
            "save_song_as",
            "rename_song",
            "delete_song",
            "delete_pattern",
        ]
    );
    for name in operation_names() {
        // A payload-validation failure proves the name reached dispatch
        // parsing; an unknown-operation rejection would mean table drift.
        // A non-object body is invalid for every operation, list_songs too.
        let error = parse_operation(name, &json!([1, 2, 3]))
            .expect_err("probe payload is invalid for every operation");
        assert_ne!(
            error.code(),
            "unknown_operation",
            "{name} is listed but not dispatchable"
        );
    }
    let error = parse_operation("generate_song", &json!({})).expect_err("not implemented");
    assert_eq!(error.code(), "unknown_operation");
    assert_eq!(error.status(), 404);
}

#[test]
fn reference_examples_parse_to_their_operations() {
    let endpoint = super::started_app().endpoint;
    let text = operation_reference();
    for (operation, body) in [
        ("list_songs", "{}"),
        ("rename_pattern", "{\"pattern_id\": 1, \"name\": \"Lead\"}"),
        ("delete_pattern", "{\"pattern_id\": 1, \"confirm\": true}"),
        ("new_song", "{\"discard\": true}"),
        ("open_song", "{\"name\": \"anthem\", \"discard\": true}"),
        ("save_song", "{}"),
        (
            "save_song_as",
            "{\"name\": \"anthem2\", \"overwrite\": true}",
        ),
        (
            "rename_song",
            "{\"name\": \"anthem\", \"new_name\": \"anthem2\"}",
        ),
        ("delete_song", "{\"name\": \"anthem\", \"confirm\": true}"),
    ] {
        assert!(text.contains(operation), "example section for {operation}");
        let request = TestRequest::post(&endpoint, operation, body);
        assert!(request.render().contains(&format!("/op/{operation} ")));
        let parsed = parse_operation(
            operation,
            &serde_json::from_str(body).expect("example JSON"),
        );
        assert!(parsed.is_ok(), "{operation} example parses: {parsed:?}");
    }
}

#[test]
fn rejection_statuses_match_the_documented_table() {
    let cases: [(ApiRejection, u16, &str); 5] = [
        (ApiRejection::unauthorized(), 401, "unauthorized"),
        (ApiRejection::forbidden("no"), 403, "forbidden"),
        (
            ApiRejection::unknown_operation("x"),
            404,
            "unknown_operation",
        ),
        (ApiRejection::payload_too_large(), 413, "payload_too_large"),
        (
            ApiRejection::validation_failed("bad"),
            400,
            "validation_failed",
        ),
    ];
    for (rejection, status, code) in cases {
        assert_eq!(rejection.status(), status);
        assert_eq!(rejection.code(), code);
    }
}
