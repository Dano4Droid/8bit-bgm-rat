//! Song file operations over real HTTP: confirm flags, binding transitions
//! and structured errors through the shared operation layer, with the
//! filesystem and live app state as the observable evidence.

use serde_json::json;

use super::{HttpResponse, StartedApp, TestRequest, exchange, started_app};
use crate::storage::{save_song, song_path};

fn post(server: &mut StartedApp, operation: &str, body: serde_json::Value) -> HttpResponse {
    let request = TestRequest::post(&server.endpoint, operation, body.to_string());
    exchange(server, &request.render())
}

fn ok_result(response: &HttpResponse) -> serde_json::Value {
    assert_eq!(response.status, 200, "{response:?}");
    let body = response.json();
    assert_eq!(body["ok"], true);
    body["result"].clone()
}

fn assert_error(response: &HttpResponse, status: u16, code: &str) {
    assert_eq!(response.status, status, "{response:?}");
    assert_eq!(response.json()["ok"], false);
    assert_eq!(response.error_code(), code);
}

/// Seed two song files through the API itself and bind `bound`.
fn seed_two(server: &mut StartedApp, bound: &str) {
    ok_result(&post(server, "save_song_as", json!({ "name": "Alpha" })));
    ok_result(&post(server, "save_song_as", json!({ "name": "Beta" })));
    if bound == "Alpha" {
        ok_result(&post(server, "open_song", json!({ "name": "Alpha" })));
    }
    assert_eq!(server.app.filename(), Some(bound));
}

#[test]
fn save_song_as_then_save_song_round_trip_through_the_api() {
    let mut server = started_app();

    // Untitled: there is no binding to save to.
    let response = post(&mut server, "save_song", json!({}));
    assert_error(&response, 400, "validation_failed");

    let result = ok_result(&post(
        &mut server,
        "save_song_as",
        json!({ "name": "Alpha" }),
    ));
    assert_eq!(result["name"], "Alpha");
    assert_eq!(result["previous_name"], serde_json::Value::Null);
    assert_eq!(result["summary"], "Saved song as \"Alpha\"");
    assert_eq!(server.app.filename(), Some("Alpha"));
    assert!(!server.app.dirty);
    assert!(song_path(server._directory.path(), "Alpha").exists());

    server.app.mark_edited();
    let result = ok_result(&post(&mut server, "save_song", json!({})));
    assert_eq!(result["filename"], "Alpha");
    assert_eq!(result["summary"], "Saved song \"Alpha\"");
    assert!(!server.app.dirty, "API save clears dirty like UI Save");
}

#[test]
fn save_song_as_carry_response_shape_has_no_carried_marker() {
    let mut server = started_app();
    ok_result(&post(
        &mut server,
        "save_song_as",
        json!({ "name": "Alpha" }),
    ));

    // Alpha is bound and Beta is brand-new: the carry branch.
    let result = ok_result(&post(
        &mut server,
        "save_song_as",
        json!({ "name": "Beta" }),
    ));
    assert_eq!(result["previous_name"], "Alpha");
    assert_eq!(result["name"], "Beta");
    assert_eq!(result["filename"], "Beta");
    assert_eq!(result["summary"], "Saved song as \"Beta\"");
    let object = result.as_object().expect("result object");
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["filename", "name", "previous_name", "summary"],
        "the carried marker stays internal to summary routing"
    );
    assert_eq!(server.app.filename(), Some("Beta"));
}

#[test]
fn save_song_as_onto_an_existing_file_needs_the_overwrite_flag() {
    let mut server = started_app();
    seed_two(&mut server, "Beta");

    let response = post(&mut server, "save_song_as", json!({ "name": "Alpha" }));
    assert_error(&response, 409, "confirmation_needed");
    assert_eq!(server.app.filename(), Some("Beta"), "binding unchanged");

    let result = ok_result(&post(
        &mut server,
        "save_song_as",
        json!({ "name": "Alpha", "overwrite": true }),
    ));
    assert_eq!(result["previous_name"], "Beta");
    assert_eq!(server.app.filename(), Some("Alpha"));
}

#[test]
fn new_and_open_over_dirty_need_the_discard_flag() {
    let mut server = started_app();
    seed_two(&mut server, "Beta");

    server.app.mark_edited();
    let response = post(&mut server, "new_song", json!({}));
    assert_error(&response, 409, "confirmation_needed");
    assert_eq!(server.app.filename(), Some("Beta"));

    let result = ok_result(&post(&mut server, "new_song", json!({ "discard": true })));
    assert_eq!(result["filename"], serde_json::Value::Null);
    assert_eq!(server.app.filename(), None);
    assert!(!server.app.dirty);

    ok_result(&post(
        &mut server,
        "save_song_as",
        json!({ "name": "Gamma" }),
    ));
    server.app.mark_edited();
    let response = post(&mut server, "open_song", json!({ "name": "Alpha" }));
    assert_error(&response, 409, "confirmation_needed");
    assert_eq!(server.app.filename(), Some("Gamma"));

    let result = ok_result(&post(
        &mut server,
        "open_song",
        json!({ "name": "Alpha", "discard": true }),
    ));
    assert_eq!(result["filename"], "Alpha");
    assert_eq!(result["summary"], "Opened song \"Alpha\"");
    assert_eq!(server.app.filename(), Some("Alpha"));
    assert!(!server.app.dirty);
}

#[test]
fn open_missing_and_traversal_names_keep_structured_codes() {
    let mut server = started_app();

    let response = post(&mut server, "open_song", json!({ "name": "Missing" }));
    assert_error(&response, 404, "not_found");

    for bad in ["../evil", "a/b", r"a\b"] {
        let response = post(
            &mut server,
            "open_song",
            json!({ "name": bad, "discard": true }),
        );
        assert_error(&response, 400, "validation_failed");
    }
    assert_eq!(server.app.filename(), None, "refused opens bind nothing");
}

#[test]
fn rename_song_moves_files_and_rebinds_only_the_open_song() {
    let mut server = started_app();
    seed_two(&mut server, "Beta");
    let directory = server._directory.path().to_owned();

    let result = ok_result(&post(
        &mut server,
        "rename_song",
        json!({ "name": "Alpha", "new_name": "Moved" }),
    ));
    assert_eq!(result["changed"], true);
    assert_eq!(result["was_open"], false);
    assert_eq!(result["summary"], "Renamed song \"Alpha\" to \"Moved\"");
    assert!(!song_path(&directory, "Alpha").exists());
    assert!(song_path(&directory, "Moved").exists());
    assert_eq!(
        server.app.filename(),
        Some("Beta"),
        "other rename leaves binding"
    );

    let result = ok_result(&post(
        &mut server,
        "rename_song",
        json!({ "name": "Beta", "new_name": "Final" }),
    ));
    assert_eq!(result["was_open"], true);
    assert_eq!(server.app.filename(), Some("Final"), "open rename rebinds");

    // Onto the bound target: refused outright, even though it exists and
    // would otherwise be the overwrite-flag path.
    let response = post(
        &mut server,
        "rename_song",
        json!({ "name": "Moved", "new_name": "Final", "overwrite": true }),
    );
    assert_error(&response, 400, "validation_failed");
    assert!(song_path(&directory, "Moved").exists());
    assert!(song_path(&directory, "Final").exists());

    // Onto an existing unbound target without the flag: confirmation_needed.
    let spare_song = server.app.song.clone().expect("open song");
    save_song(&song_path(&directory, "Spare"), &spare_song).expect("seed spare");
    let response = post(
        &mut server,
        "rename_song",
        json!({ "name": "Moved", "new_name": "Spare" }),
    );
    assert_error(&response, 409, "confirmation_needed");
    assert!(song_path(&directory, "Moved").exists());
    assert!(song_path(&directory, "Spare").exists());

    // Missing payload fields are payload validation, before dispatch.
    let response = post(&mut server, "rename_song", json!({ "name": "Moved" }));
    assert_error(&response, 400, "validation_failed");
}

#[test]
fn delete_song_needs_confirm_and_open_delete_leaves_the_document_untitled() {
    let mut server = started_app();
    seed_two(&mut server, "Beta");
    let directory = server._directory.path().to_owned();
    let before = server.app.song.clone();

    let response = post(&mut server, "delete_song", json!({ "name": "Alpha" }));
    assert_error(&response, 409, "confirmation_needed");
    assert!(song_path(&directory, "Alpha").exists(), "nothing deleted");

    let result = ok_result(&post(
        &mut server,
        "delete_song",
        json!({ "name": "Alpha", "confirm": true }),
    ));
    assert_eq!(result["was_open"], false);
    assert_eq!(result["summary"], "Deleted song \"Alpha\"");
    assert!(!song_path(&directory, "Alpha").exists());
    assert_eq!(server.app.filename(), Some("Beta"));
    assert!(!server.app.dirty);

    let result = ok_result(&post(
        &mut server,
        "delete_song",
        json!({ "name": "Beta", "confirm": true }),
    ));
    assert_eq!(result["was_open"], true);
    assert_eq!(server.app.filename(), None);
    assert_eq!(server.app.song, before, "document stays open");
    assert!(server.app.dirty, "untitled after open delete is unsaved");

    let response = post(
        &mut server,
        "delete_song",
        json!({ "name": "Beta", "confirm": true }),
    );
    assert_error(&response, 404, "not_found");
}

#[test]
fn file_operations_never_open_a_dialog() {
    let mut server = started_app();
    seed_two(&mut server, "Beta");

    // Even the refusal paths answer immediately over the wire; the app's
    // dialog slot stays empty throughout, as the API contract requires.
    let response = post(&mut server, "delete_song", json!({ "name": "Alpha" }));
    assert_error(&response, 409, "confirmation_needed");
    ok_result(&post(
        &mut server,
        "delete_song",
        json!({ "name": "Alpha", "confirm": true }),
    ));
    assert!(server.app.dialog.is_none());
}

#[test]
fn api_rename_and_delete_refresh_the_files_table() {
    let mut server = started_app();
    seed_two(&mut server, "Beta");
    crate::ui::files::refresh(&mut server.app);
    let listed = |server: &StartedApp| {
        server
            .app
            .files
            .iter()
            .map(|row| row.name.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(listed(&server), ["Alpha", "Beta"]);

    ok_result(&post(
        &mut server,
        "rename_song",
        json!({ "name": "Alpha", "new_name": "Moved" }),
    ));
    assert_eq!(
        listed(&server),
        ["Beta", "Moved"],
        "the drain refreshes the table after an API rename"
    );

    ok_result(&post(
        &mut server,
        "delete_song",
        json!({ "name": "Moved", "confirm": true }),
    ));
    assert_eq!(
        listed(&server),
        ["Beta"],
        "the drain refreshes the table after an API delete"
    );
}

#[test]
fn save_song_as_accepts_a_historically_named_dotted_target() {
    let mut server = started_app();
    let result = ok_result(&post(
        &mut server,
        "save_song_as",
        json!({ "name": "my.song" }),
    ));
    assert_eq!(result["filename"], "my.song");
    assert_eq!(server.app.filename(), Some("my.song"));
    assert!(song_path(server._directory.path(), "my.song").exists());
}
