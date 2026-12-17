//! Playback, settings, template and export operations over real TLS
//! (ticket 07): app-state effects, loop dirty parity, template flags and
//! errors, and export output, all against the live app state.

use serde_json::json;

use super::{HttpResponse, StartedApp, TestRequest, exchange, reference_pattern, started_app};
use crate::storage::{SETTINGS_FILE_NAME, SettingsStore, load_template, template_path};
use crate::ui::playback::PlaybackKind;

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

#[test]
fn playback_start_stop_and_reads_over_the_wire() {
    let mut server = started_app();

    let result = ok_result(&post(&mut server, "get_playback", json!({})));
    assert_eq!(result["kind"], "stopped");
    assert_eq!(result["looping"], true);
    assert!(
        result.get("summary").is_none(),
        "reads carry no summary key"
    );

    // The started app has a pattern but no arrangement slots yet.
    let response = post(&mut server, "start_song_playback", json!({}));
    assert_error(&response, 400, "validation_failed");
    assert!(
        response.json()["error"]["message"]
            .as_str()
            .unwrap()
            .contains("arrangement has no slots")
    );
    assert_eq!(server.app.playing, PlaybackKind::Stopped);

    reference_pattern(&mut server);
    let result = ok_result(&post(&mut server, "start_song_playback", json!({})));
    assert_eq!(result["kind"], "song");
    assert_eq!(
        result["summary"],
        serde_json::Value::Null,
        "app-state: no summary"
    );
    assert_eq!(server.app.playing, PlaybackKind::Song);
    assert!(!server.app.dirty, "playback never dirties the song");
    assert!(server.app.undo.is_empty(), "playback takes no snapshot");

    let result = ok_result(&post(&mut server, "get_playback", json!({})));
    assert_eq!(result["kind"], "song");

    let result = ok_result(&post(&mut server, "stop_playback", json!({})));
    assert_eq!(result["kind"], "stopped");
    assert_eq!(result["previous"], "song");
    assert_eq!(result["summary"], serde_json::Value::Null);
    assert_eq!(server.app.playing, PlaybackKind::Stopped);
    assert!(!server.app.dirty);
    assert!(server.app.undo.is_empty());
}

#[test]
fn input_octave_get_set_and_refusals_over_the_wire() {
    let mut server = started_app();

    let result = ok_result(&post(&mut server, "get_settings", json!({})));
    assert_eq!(result["input_octave"], 2);
    assert!(result.get("summary").is_none());

    let result = ok_result(&post(
        &mut server,
        "set_input_octave",
        json!({ "input_octave": 4 }),
    ));
    assert_eq!(result["input_octave"], 4);
    assert_eq!(result["changed"], true);
    assert_eq!(result["summary"], serde_json::Value::Null);
    assert_eq!(server.app.input_octave(), 4);
    assert!(!server.app.dirty);
    assert!(server.app.undo.is_empty());
    let store = SettingsStore::new(server._directory.path().join(SETTINGS_FILE_NAME));
    assert_eq!(store.load().input_octave, 4, "the set persists settings");

    let response = post(
        &mut server,
        "set_input_octave",
        json!({ "input_octave": 9 }),
    );
    assert_error(&response, 400, "validation_failed");
    assert_eq!(server.app.input_octave(), 4);

    let response = post(&mut server, "set_input_octave", json!({}));
    assert_error(&response, 400, "validation_failed");
}

#[test]
fn song_looping_dirty_parity_over_the_wire() {
    let mut server = started_app();
    assert!(server.app.song.as_ref().unwrap().playback.looping);

    let result = ok_result(&post(
        &mut server,
        "set_song_looping",
        json!({ "looping": false }),
    ));
    assert_eq!(result["looping"], false);
    assert_eq!(result["changed"], true);
    assert_eq!(result["summary"], "Turned song looping off");
    assert!(!server.app.song.as_ref().unwrap().playback.looping);
    assert!(server.app.dirty, "looping keeps the dirty carve-out");
    assert!(server.app.undo.is_empty(), "…with no undo snapshot");

    let result = ok_result(&post(
        &mut server,
        "set_song_looping",
        json!({ "looping": false }),
    ));
    assert_eq!(result["changed"], false);
    assert_eq!(result["summary"], serde_json::Value::Null);

    // The flag is required: a missing boolean is not a silent false.
    let response = post(&mut server, "set_song_looping", json!({}));
    assert_error(&response, 400, "validation_failed");
}

#[test]
fn template_lifecycle_over_the_wire() {
    let mut server = started_app();

    let result = ok_result(&post(&mut server, "list_templates", json!({})));
    assert_eq!(result["templates"].as_array().unwrap().len(), 0);
    assert!(result.get("summary").is_none());

    let result = ok_result(&post(
        &mut server,
        "create_template",
        json!({ "name": "Kit" }),
    ));
    assert_eq!(result["name"], "Kit");
    assert_eq!(result["overwritten"], false);
    assert_eq!(result["summary"], "Saved template \"Kit\"");
    let kit_path = template_path(server._directory.path(), "Kit");
    assert!(kit_path.exists());
    assert!(
        server.app.templates.iter().any(|row| row.name == "Kit"),
        "the Configs table refreshes after an API create"
    );

    let response = post(&mut server, "create_template", json!({ "name": "Kit" }));
    assert_error(&response, 409, "confirmation_needed");

    let result = ok_result(&post(
        &mut server,
        "rename_template",
        json!({ "name": "Kit", "new_name": "Kit2" }),
    ));
    assert_eq!(result["previous_name"], "Kit");
    assert_eq!(result["changed"], true);
    assert!(!kit_path.exists());
    assert!(template_path(server._directory.path(), "Kit2").exists());
    assert!(
        server.app.templates.iter().any(|row| row.name == "Kit2")
            && !server.app.templates.iter().any(|row| row.name == "Kit"),
        "the table follows the rename"
    );

    ok_result(&post(
        &mut server,
        "create_template",
        json!({ "name": "Other" }),
    ));
    let response = post(
        &mut server,
        "rename_template",
        json!({ "name": "Kit2", "new_name": "Other" }),
    );
    assert_error(&response, 409, "confirmation_needed");

    let other_path = template_path(server._directory.path(), "Other");
    let response = post(&mut server, "delete_template", json!({ "name": "Other" }));
    assert_error(&response, 409, "confirmation_needed");
    assert!(other_path.exists(), "an unconfirmed delete changes nothing");

    let result = ok_result(&post(
        &mut server,
        "delete_template",
        json!({ "name": "Other", "confirm": true }),
    ));
    assert_eq!(result["summary"], "Deleted template \"Other\"");
    assert!(!other_path.exists());
    assert!(!server.app.templates.iter().any(|row| row.name == "Other"));
    assert!(!server.app.dirty, "template file ops never dirty the song");
    assert!(server.app.undo.is_empty());

    let result = ok_result(&post(&mut server, "list_templates", json!({})));
    let names: Vec<&str> = result["templates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Kit2"]);
}

#[test]
fn save_and_apply_template_over_the_wire() {
    let mut server = started_app();
    server.app.song.as_mut().unwrap().libraries.tones[0].name = "from song".to_owned();

    let result = ok_result(&post(
        &mut server,
        "save_template_from_song",
        json!({ "name": "Kit" }),
    ));
    assert_eq!(result["overwritten"], false);
    let path = template_path(server._directory.path(), "Kit");
    let saved = load_template(&path).expect("saved template loads");
    assert_eq!(saved.libraries.tones[0].name, "from song");

    let response = post(
        &mut server,
        "save_template_from_song",
        json!({ "name": "Kit" }),
    );
    assert_error(&response, 409, "confirmation_needed");

    server.app.song.as_mut().unwrap().libraries.tones[0].name = "changed".to_owned();
    server.app.undo.clear();
    server.app.dirty = false;
    let result = ok_result(&post(
        &mut server,
        "apply_template",
        json!({ "name": "Kit" }),
    ));
    assert_eq!(result["summary"], "Applied template \"Kit\"");
    assert_eq!(
        server.app.song.as_ref().unwrap().libraries.tones[0].name,
        "from song"
    );
    assert!(server.app.dirty, "apply is a document mutation");
    assert_eq!(server.app.undo.len(), 1, "one undo snapshot");

    let response = post(&mut server, "apply_template", json!({ "name": "Ghost" }));
    assert_error(&response, 404, "not_found");

    let response = post(&mut server, "create_template", json!({ "name": "../evil" }));
    assert_error(&response, 400, "validation_failed");
}

#[test]
fn export_song_over_the_wire() {
    let mut server = started_app();
    reference_pattern(&mut server);
    let export_file = server._directory.path().join("export").join("music.json");

    let result = ok_result(&post(&mut server, "export_song", json!({})));
    assert_eq!(result["path"], "export/music.json");
    assert_eq!(result["bars"], 2);
    assert_eq!(result["patterns"], 1);
    assert_eq!(result["summary"], "Exported song to export/music.json");
    let bytes = std::fs::read(&export_file).expect("export file exists");
    assert!(bytes.ends_with(b"\n"));
    let parsed: serde_json::Value = serde_json::from_slice(&bytes).expect("export parses");
    assert_eq!(parsed.as_array().unwrap().len(), 4, "four channels");
    assert!(!server.app.dirty, "export does not dirty");
    assert!(server.app.undo.is_empty(), "export takes no snapshot");

    server.app.song.as_mut().unwrap().arrangement.clear();
    let response = post(&mut server, "export_song", json!({}));
    assert_error(&response, 400, "validation_failed");
    assert_eq!(
        std::fs::read(&export_file).unwrap(),
        bytes,
        "a refused export leaves the previous file byte-identical"
    );
}

#[test]
fn tracker_playback_and_octave_range_refusal_over_the_wire() {
    let mut server = started_app();

    // No tracker is open: the start refuses structurally.
    let response = post(&mut server, "start_tracker_playback", json!({}));
    assert_error(&response, 400, "validation_failed");
    assert_eq!(server.app.playing, PlaybackKind::Stopped);

    let pattern_id = server.pattern_id;
    crate::ui::tracker::open(&mut server.app, pattern_id, None);
    let result = ok_result(&post(&mut server, "start_tracker_playback", json!({})));
    assert_eq!(result["kind"], "tracker");
    assert_eq!(result["summary"], serde_json::Value::Null);
    assert_eq!(server.app.playing, PlaybackKind::Tracker);
    assert!(!server.app.dirty);
    assert!(server.app.undo.is_empty());

    // The octave set refuses (403) inside a tracker range selection.
    server.app.tracker.as_mut().unwrap().range_anchor = Some((1, 0));
    let response = post(
        &mut server,
        "set_input_octave",
        json!({ "input_octave": 3 }),
    );
    assert_error(&response, 403, "forbidden");
    assert_eq!(server.app.input_octave(), 2);

    server.app.tracker.as_mut().unwrap().range_anchor = None;
    let result = ok_result(&post(
        &mut server,
        "set_input_octave",
        json!({ "input_octave": 3 }),
    ));
    assert_eq!(result["changed"], true);
    assert_eq!(server.app.input_octave(), 3);
}

fn live_document(server: &StartedApp) -> serde_json::Value {
    serde_json::to_value(server.app.song.as_ref().expect("open song"))
        .expect("live song serializes")
}

fn without_pattern_chords(mut document: serde_json::Value) -> serde_json::Value {
    for pattern in document["patterns"].as_array_mut().expect("patterns array") {
        pattern
            .as_object_mut()
            .expect("pattern object")
            .remove("chord");
    }
    document
}

#[test]
fn get_song_returns_the_live_document_over_the_wire() {
    let mut server = started_app();
    let pattern_id = server.pattern_id;

    let result = ok_result(&post(&mut server, "get_song", json!({})));
    assert!(
        result.get("summary").is_none(),
        "reads carry no summary key"
    );
    assert_eq!(result["filename"], serde_json::Value::Null);
    assert_eq!(result["dirty"], false);
    assert_eq!(
        result["document"]["patterns"][0]["chord"],
        serde_json::Value::Null
    );
    assert_eq!(
        without_pattern_chords(result["document"].clone()),
        live_document(&server)
    );
    assert_eq!(result["document"]["format"], "8bit-bgm-rat-song");
    assert_eq!(result["document"]["version"], 1);
    assert_eq!(
        result["document"]["patterns"][0]["id"],
        json!(server.pattern_id)
    );
    assert!(result["document"]["libraries"]["tones"].is_array());
    assert!(result["document"]["playback"]["loop"].is_boolean());
    assert!(server.app.undo.is_empty() && !server.app.dirty);

    // A wire mutation shows up in the next read; the read adds no snapshot.
    let renamed = ok_result(&post(
        &mut server,
        "rename_pattern",
        json!({ "pattern_id": pattern_id, "name": "Lead" }),
    ));
    assert_eq!(renamed["summary"], "Renamed pattern \"Lead\"");
    let undo_before = server.app.undo.len();
    let result = ok_result(&post(&mut server, "get_song", json!({})));
    assert!(result.get("summary").is_none());
    assert_eq!(result["filename"], serde_json::Value::Null);
    assert_eq!(result["dirty"], true);
    assert_eq!(result["document"]["patterns"][0]["name"], "Lead");
    assert_eq!(
        without_pattern_chords(result["document"].clone()),
        live_document(&server)
    );
    assert_eq!(server.app.undo.len(), undo_before);

    // Saving binds a filename and clears dirty on the next read.
    ok_result(&post(
        &mut server,
        "save_song_as",
        json!({ "name": "anthem" }),
    ));
    let undo_before = server.app.undo.len();
    let result = ok_result(&post(&mut server, "get_song", json!({})));
    assert!(result.get("summary").is_none());
    assert_eq!(result["filename"], "anthem");
    assert_eq!(result["dirty"], false);
    assert_eq!(
        without_pattern_chords(result["document"].clone()),
        live_document(&server)
    );
    assert_eq!(server.app.undo.len(), undo_before);
    assert!(!server.app.dirty);
}
