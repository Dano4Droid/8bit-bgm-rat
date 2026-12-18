//! Ticket 05 families over real loopback TLS: song/pattern/arrangement
//! edits and step edits mutate the live app through the shared layer, carry
//! summaries exactly when the manual action changes something, keep the
//! play-range/transpose carve-outs, and answer structured errors.

use serde_json::{Value, json};

use super::{HttpResponse, StartedApp, TestRequest, exchange, pattern_name, started_app};

fn post(server: &mut StartedApp, operation: &str, body: Value) -> HttpResponse {
    let request = TestRequest::post(&server.endpoint, operation, body.to_string());
    exchange(server, &request.render())
}

fn ok_result(response: &HttpResponse) -> Value {
    assert_eq!(response.status, 200, "{response:?}");
    let body = response.json();
    assert_eq!(body["ok"], true, "{response:?}");
    body["result"].clone()
}

#[test]
fn set_song_metadata_mutates_with_a_summary_and_noops_when_unchanged() {
    let mut server = started_app();

    let result = ok_result(&post(
        &mut server,
        "set_song_metadata",
        json!({ "title": "Anthem", "author": "Rat" }),
    ));
    assert_eq!(result["title"], "Anthem");
    assert_eq!(result["author"], "Rat");
    assert_eq!(result["changed"], true);
    assert_eq!(result["summary"], "Updated song metadata");
    assert_eq!(
        server.app.song.as_ref().expect("song").metadata.title,
        "Anthem"
    );
    assert_eq!(server.app.undo.len(), 1);
    assert!(server.app.dirty);

    let result = ok_result(&post(
        &mut server,
        "set_song_metadata",
        json!({ "title": "Anthem" }),
    ));
    assert_eq!(result["changed"], false);
    assert_eq!(result["summary"], Value::Null);
    assert_eq!(server.app.undo.len(), 1, "the no-op took no snapshot");
}

#[test]
fn reads_carry_no_summary() {
    let mut server = started_app();
    let result = ok_result(&post(&mut server, "list_songs", json!({})));
    assert!(result.get("summary").is_none(), "{result}");
    assert!(server.app.undo.is_empty() && !server.app.dirty);
}

#[test]
fn new_copy_and_move_pattern_share_the_ui_pool_semantics() {
    let mut server = started_app();
    let first = server.pattern_id;

    let created = ok_result(&post(&mut server, "new_pattern", json!({ "name": "Lead" })));
    let second = created["pattern_id"].as_u64().expect("new id");
    assert_eq!(created["summary"], "Created pattern \"Lead\"");

    let copied = ok_result(&post(
        &mut server,
        "copy_pattern",
        json!({ "pattern_id": first }),
    ));
    assert_eq!(copied["source_pattern_id"], json!(first));
    assert!(copied["name"].as_str().expect("name").ends_with('*'));

    let moved = ok_result(&post(
        &mut server,
        "move_pattern",
        json!({ "pattern_id": first, "to_index": 2 }),
    ));
    assert_eq!(
        (moved["from"].clone(), moved["to"].clone()),
        (json!(0), json!(2))
    );
    let names: Vec<String> = server
        .app
        .song
        .as_ref()
        .expect("song")
        .patterns
        .iter()
        .map(|pattern| pattern.name.clone())
        .collect();
    assert_eq!(names[2], pattern_name(&server, first));

    let response = post(
        &mut server,
        "move_pattern",
        json!({ "pattern_id": second, "to_index": 99 }),
    );
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");

    let response = post(
        &mut server,
        "copy_pattern",
        json!({ "pattern_id": 999_999 }),
    );
    assert_eq!(response.status, 404, "{response:?}");
    assert_eq!(response.error_code(), "not_found");
    assert_eq!(
        server.app.undo.len(),
        3,
        "only the three mutations snapshot"
    );
    assert!(server.app.dirty);
}

#[test]
fn arrangement_edits_apply_live_and_clamp_the_cursor_on_remove() {
    let mut server = started_app();
    let id = server.pattern_id;
    let name = pattern_name(&server, id);

    let inserted = ok_result(&post(
        &mut server,
        "insert_arrangement_reference",
        json!({ "pattern_id": id, "slot": 0 }),
    ));
    assert_eq!(
        inserted["summary"],
        format!("Inserted pattern \"{name}\" at arrangement slot 0")
    );

    ok_result(&post(
        &mut server,
        "duplicate_arrangement_slot",
        json!({ "slot": 0 }),
    ));
    assert_eq!(
        server.app.song.as_ref().expect("song").arrangement,
        [id, id]
    );

    // The drain clamps a stranded arrangement cursor after a removal, as
    // the UI handler does.
    server.app.arrangement_selection = 7;
    let removed = ok_result(&post(
        &mut server,
        "remove_arrangement_slot",
        json!({ "slot": 1 }),
    ));
    assert_eq!(
        removed["summary"],
        format!("Removed arrangement slot 1 (pattern \"{name}\")")
    );
    assert_eq!(server.app.arrangement_selection, 0);

    let response = post(&mut server, "remove_arrangement_slot", json!({ "slot": 9 }));
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");
}

#[test]
fn play_range_and_bpm_keep_their_undo_carveouts_over_the_api() {
    let mut server = started_app();
    let id = server.pattern_id;
    server.app.song.as_mut().expect("song").arrangement = vec![id, id];
    server.app.song.as_mut().expect("song").playback.play_end = 1;

    let result = ok_result(&post(
        &mut server,
        "set_play_range",
        json!({ "play_start": 1 }),
    ));
    assert_eq!(result["changed"], true);
    assert_eq!(result["summary"], "Set play range 1-1");
    assert!(server.app.dirty, "a changed range marks dirty");
    assert!(
        server.app.undo.is_empty(),
        "the carve-out takes no snapshot"
    );

    let result = ok_result(&post(&mut server, "reset_play_range", json!({})));
    assert_eq!(result["changed"], true);
    assert_eq!(result["summary"], "Set play range 0-1");
    assert!(server.app.undo.is_empty());

    // Same-range writes are clean no-ops over the API too: no dirty mark, no
    // snapshot, no summary, and the status line and export summary survive.
    server.app.dirty = false;
    server.app.set_status("pending");
    let export_before = Some(crate::ui::export::summary(server.app.song.as_ref()));
    server.app.export_summary = export_before.clone();
    let result = ok_result(&post(
        &mut server,
        "set_play_range",
        json!({ "play_start": 0, "play_end": 1 }),
    ));
    assert_eq!(result["changed"], false);
    assert_eq!(result["summary"], Value::Null);
    assert!(!server.app.dirty, "a no-op set leaves the song clean");
    assert_eq!(server.app.status_message(), Some("pending"));
    assert_eq!(server.app.export_summary, export_before);
    assert!(server.app.undo.is_empty(), "no-ops take no snapshot");

    let result = ok_result(&post(&mut server, "reset_play_range", json!({})));
    assert_eq!(result["changed"], false);
    assert_eq!(result["summary"], Value::Null);
    assert!(!server.app.dirty, "a no-op reset leaves the song clean");
    assert_eq!(server.app.status_message(), Some("pending"));
    assert_eq!(server.app.export_summary, export_before);
    assert!(server.app.undo.is_empty());

    let result = ok_result(&post(&mut server, "cycle_song_bpm", json!({ "delta": 1 })));
    assert_eq!(result["speed"], 192);
    assert_eq!(result["summary"], "Set song BPM to 150");
    assert_eq!(server.app.song.as_ref().expect("song").generator.speed, 192);
    assert_eq!(
        server.app.song.as_ref().expect("song").generator.preset,
        None
    );
    assert_eq!(server.app.undo.len(), 1, "the BPM cycle snapshots once");
}

#[test]
fn step_lane_note_mutates_validates_and_summarises() {
    let mut server = started_app();
    let id = server.pattern_id;
    let name = pattern_name(&server, id);

    let result = ok_result(&post(
        &mut server,
        "set_step_lane_note",
        json!({ "pattern_id": id, "step": 0, "lane": "melody", "note": 36 }),
    ));
    assert_eq!(result["note"], 36);
    assert_eq!(
        result["summary"],
        format!("Set melody step 0 of pattern \"{name}\" to pitch 36")
    );
    assert_eq!(server.app.undo.len(), 1);

    let result = ok_result(&post(
        &mut server,
        "set_step_lane_note",
        json!({ "pattern_id": id, "step": 0, "lane": "melody", "note": 36 }),
    ));
    assert_eq!(result["changed"], false);
    assert_eq!(result["summary"], Value::Null);
    assert_eq!(server.app.undo.len(), 1);

    for (body, status, code) in [
        (
            json!({ "pattern_id": id, "step": 0, "lane": "melody", "note": 60 }),
            400,
            "validation_failed",
        ),
        (
            json!({ "pattern_id": id, "step": 0, "lane": "banjo", "note": 36 }),
            400,
            "validation_failed",
        ),
        (
            json!({ "pattern_id": 999_999, "step": 0, "lane": "melody", "note": 36 }),
            404,
            "not_found",
        ),
    ] {
        let response = post(&mut server, "set_step_lane_note", body);
        assert_eq!(response.status, status, "{response:?}");
        assert_eq!(response.error_code(), code, "{response:?}");
    }
    assert_eq!(server.app.undo.len(), 1, "refusals took no snapshot");
}

#[test]
fn transpose_over_the_api_keeps_the_no_snapshot_carveout_and_playing_refusal() {
    let mut server = started_app();
    let id = server.pattern_id;
    ok_result(&post(
        &mut server,
        "set_step_lane_note",
        json!({ "pattern_id": id, "step": 0, "lane": "melody", "note": 36 }),
    ));
    let undo_before = server.app.undo.len();

    let result = ok_result(&post(
        &mut server,
        "transpose_step_range",
        json!({ "pattern_id": id, "start_step": 0, "end_step": 0, "lanes": ["melody"], "delta": 2 }),
    ));
    assert_eq!(result["changed_count"], 1);
    assert_eq!(
        result["note"],
        Value::Null,
        "transpose results carry no note"
    );
    assert_eq!(
        server.app.undo.len(),
        undo_before,
        "transpose took no snapshot"
    );

    server.app.song.as_mut().expect("song").arrangement = vec![id];
    server.app.toggle_song_transport();
    assert!(server.app.is_playing(), "transport running");
    let response = post(
        &mut server,
        "transpose_step_range",
        json!({ "pattern_id": id, "start_step": 0, "end_step": 0, "lanes": ["melody"], "delta": 1 }),
    );
    assert_eq!(response.status, 403, "{response:?}");
    assert_eq!(response.error_code(), "forbidden");
}

#[test]
fn timing_and_lane_controls_validate_over_the_api() {
    let mut server = started_app();
    let id = server.pattern_id;

    let result = ok_result(&post(
        &mut server,
        "set_step_timing",
        json!({ "pattern_id": id, "step": 0, "speed": 200, "meter": {"num": 3, "den": 4} }),
    ));
    assert_eq!(result["speed"], 200);
    assert_eq!(result["meter"], json!({ "num": 3, "den": 4 }));
    assert_eq!(result["changed"], true);

    let response = post(
        &mut server,
        "set_step_timing",
        json!({ "pattern_id": id, "step": 2, "meter": {"num": 3, "den": 4} }),
    );
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");

    let result = ok_result(&post(
        &mut server,
        "set_lane_controls",
        json!({ "pattern_id": id, "step": 0, "lane": "melody", "volume": 5, "gate": null }),
    ));
    assert_eq!(result["volume"], 5);
    assert_eq!(result["gate"], Value::Null);
    assert_eq!(server.app.undo.len(), 2);

    let response = post(
        &mut server,
        "set_lane_controls",
        json!({ "pattern_id": id, "step": 0, "lane": "melody", "tone": 999_999 }),
    );
    assert_eq!(response.status, 404, "{response:?}");
    assert_eq!(response.error_code(), "not_found");
    assert_eq!(server.app.undo.len(), 2);
}

#[test]
fn arrangement_and_step_clear_public_ops_over_the_api() {
    let mut server = started_app();
    let id = server.pattern_id;

    // Replace on an empty arrangement inserts, like the manual action.
    let replaced = ok_result(&post(
        &mut server,
        "replace_arrangement_reference",
        json!({ "pattern_id": id, "slot": 0 }),
    ));
    assert_eq!(replaced["inserted"], true);
    assert_eq!(replaced["previous_pattern_id"], Value::Null);

    // Duplicate the slot as a new cloned pattern, then swap the slots.
    let duplicated = ok_result(&post(
        &mut server,
        "duplicate_arrangement_slot_as_pattern",
        json!({ "slot": 0 }),
    ));
    let clone_id = duplicated["pattern_id"].as_u64().expect("clone id");
    assert_eq!(duplicated["slot"], 1);
    assert_eq!(
        server.app.song.as_ref().expect("song").arrangement,
        vec![id, clone_id]
    );

    let moved = ok_result(&post(
        &mut server,
        "move_arrangement_slot",
        json!({ "slot": 0, "to": 1 }),
    ));
    assert_eq!(moved["changed"], true);
    assert_eq!(
        server.app.song.as_ref().expect("song").arrangement,
        vec![clone_id, id]
    );

    // Seed a note and a timing override, then clear each through the API.
    ok_result(&post(
        &mut server,
        "set_step_lane_note",
        json!({ "pattern_id": id, "step": 0, "lane": "melody", "note": 36 }),
    ));
    ok_result(&post(
        &mut server,
        "set_step_timing",
        json!({ "pattern_id": id, "step": 0, "speed": 200 }),
    ));

    let cleared = ok_result(&post(
        &mut server,
        "clear_step_lane",
        json!({ "pattern_id": id, "step": 0, "lane": "melody" }),
    ));
    assert_eq!(cleared["changed"], true);
    assert!(
        cleared["summary"]
            .as_str()
            .expect("summary")
            .contains("Cleared")
    );
    assert_eq!(
        server
            .app
            .song
            .as_ref()
            .expect("song")
            .pattern(id)
            .expect("pattern")
            .steps[0]
            .melody
            .note,
        crate::model::note::LaneNote::Hold
    );

    let cleared = ok_result(&post(
        &mut server,
        "clear_step_timing",
        json!({ "pattern_id": id, "step": 0 }),
    ));
    assert_eq!(cleared["changed"], true);
    assert_eq!(
        server
            .app
            .song
            .as_ref()
            .expect("song")
            .pattern(id)
            .expect("pattern")
            .steps[0]
            .speed,
        None
    );

    // Block delete over the API, and the empty-selection refusal.
    ok_result(&post(
        &mut server,
        "set_step_lane_note",
        json!({ "pattern_id": id, "step": 1, "lane": "bass", "note": 30 }),
    ));
    let deleted = ok_result(&post(
        &mut server,
        "delete_step_range",
        json!({ "pattern_id": id, "start_step": 1, "end_step": 1, "lanes": ["bass"], "include_timing": false }),
    ));
    assert!(
        deleted["summary"]
            .as_str()
            .expect("summary")
            .contains("Deleted steps")
    );
    let response = post(
        &mut server,
        "delete_step_range",
        json!({ "pattern_id": id, "start_step": 0, "end_step": 1, "lanes": [], "include_timing": false }),
    );
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");
}

#[test]
fn chord_spans_and_layout_and_regen_rows_over_the_api() {
    let mut server = started_app();
    let id = server.pattern_id;

    // A hand-made pattern's regen row toggle is a no-op over the API too.
    let result = ok_result(&post(
        &mut server,
        "toggle_regen_row",
        json!({ "pattern_id": id, "lane": "drums" }),
    ));
    assert_eq!(result["changed"], false);
    assert_eq!(result["row"], Value::Null);
    assert_eq!(result["summary"], Value::Null);
    assert!(server.app.undo.is_empty() && !server.app.dirty);

    let result = ok_result(&post(
        &mut server,
        "set_pattern_layout",
        json!({ "pattern_id": id, "layout": {"sub": true, "drums": true, "reverb": false} }),
    ));
    assert_eq!(result["layout"]["sub"], true);
    assert_eq!(result["changed"], true);

    let response = post(
        &mut server,
        "set_pattern_layout",
        json!({ "pattern_id": id, "layout": {"sub": true, "drums": false, "reverb": true} }),
    );
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");

    let result = ok_result(&post(
        &mut server,
        "set_chord_span",
        json!({ "pattern_id": id, "loc": 8, "notes": "209019030909", "base": null }),
    ));
    assert_eq!(result["loc"], 0, "an empty pattern grows only step 0");
    assert_eq!(result["updated"], false);

    ok_result(&post(
        &mut server,
        "set_chord_span",
        json!({ "pattern_id": id, "loc": 8, "notes": "901093090920" }),
    ));
    let response = post(
        &mut server,
        "delete_chord_span",
        json!({ "pattern_id": id, "loc": 0 }),
    );
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");
    assert!(
        response.json()["error"]["message"]
            .as_str()
            .expect("message")
            .contains("cannot delete the step-0 span"),
        "{response:?}"
    );

    ok_result(&post(
        &mut server,
        "delete_chord_span",
        json!({ "pattern_id": id, "loc": 8 }),
    ));
    let spans = &server
        .app
        .song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern")
        .chord_spans;
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].loc, 0);
}
