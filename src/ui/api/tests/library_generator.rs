//! Ticket 06 families over real loopback TLS: library reads and
//! edits, grid cells, generator operations and the transpose
//! carve-out carry summaries exactly when the manual action changes
//! something, and refusals answer structured errors.

use serde_json::{Value, json};

use super::{HttpResponse, StartedApp, TestRequest, exchange, started_app};

pub(crate) fn post(server: &mut StartedApp, operation: &str, body: Value) -> HttpResponse {
    let request = TestRequest::post(&server.endpoint, operation, body.to_string());
    exchange(server, &request.render())
}

pub(crate) fn ok_result(response: &HttpResponse) -> Value {
    assert_eq!(response.status, 200, "{response:?}");
    let body = response.json();
    assert_eq!(body["ok"], true, "{response:?}");
    body["result"].clone()
}

#[test]
fn library_reads_carry_no_summary_and_touch_nothing() {
    let mut server = started_app();

    let result = ok_result(&post(&mut server, "get_library", json!({})));
    assert!(result.get("summary").is_none(), "{result}");
    assert!(result["library"]["tones"].is_array());
    assert!(result["library"]["presets"].is_array());

    let result = ok_result(&post(&mut server, "get_song_generator", json!({})));
    assert!(result.get("summary").is_none(), "{result}");
    assert!(result["generator"]["seed"].is_number());
    assert!(server.app.undo.is_empty() && !server.app.dirty);
}

#[test]
fn duration_and_generator_bpm_encode_over_the_wire() {
    let mut server = started_app();
    let id = server.pattern_id;
    {
        let song = server.app.song.as_mut().expect("song");
        song.generator.speed = 240;
        song.generator.step = 16;
        song.generator.meter = crate::model::step::Meter { num: 4, den: 4 };
        song.arrangement = vec![id; 10];
        song.playback.play_start = 0;
        song.playback.play_end = 9;
        song.playback.looping = true;
    }

    let result = ok_result(&post(&mut server, "get_song_duration", json!({})));
    assert!(result.get("summary").is_none(), "{result}");
    assert_eq!(result["bpm"], json!(120));
    assert_eq!(result["speed"], json!(240));
    assert_eq!(result["meter"], json!({"num": 4, "den": 4}));
    assert_eq!(result["step"], json!(16));
    assert_eq!(result["seconds_per_bar"], json!(2.0));
    assert_eq!(result["play_start"], json!(0));
    assert_eq!(result["play_end"], json!(9));
    assert_eq!(result["play_range_bars"], json!(10));
    assert_eq!(result["estimated_seconds"], json!(20.0));
    assert_eq!(result["looping"], json!(true));
    assert_eq!(result["has_timing_overrides"], json!(false));

    let result = ok_result(&post(&mut server, "get_song_generator", json!({})));
    assert_eq!(result["bpm"], json!(120), "{result}");
    assert_eq!(result["generator"]["speed"], json!(240));

    assert!(server.app.undo.is_empty() && !server.app.dirty);
}
#[test]
fn library_item_lifecycle_mutates_with_summaries_and_one_snapshot_each() {
    let mut server = started_app();

    let added = ok_result(&post(
        &mut server,
        "add_library_item",
        json!({ "kind": "tones" }),
    ));
    let id = added["id"].as_u64().expect("new tone id");
    assert_eq!(added["kind"], "tones");
    assert!(
        added["summary"]
            .as_str()
            .expect("summary")
            .starts_with("Added tone \"Tone "),
        "{added}"
    );
    assert_eq!(server.app.undo.len(), 1);
    assert!(server.app.dirty);

    let copied = ok_result(&post(
        &mut server,
        "copy_library_item",
        json!({ "kind": "tones", "id": id }),
    ));
    let copy_id = copied["id"].as_u64().expect("copy id");
    assert_eq!(copied["source_id"], json!(id));
    assert!(copied["name"].as_str().expect("name").ends_with(" copy"));

    let renamed = ok_result(&post(
        &mut server,
        "rename_library_item",
        json!({ "kind": "tones", "id": copy_id, "name": "Wire lead" }),
    ));
    assert_eq!(renamed["summary"], "Renamed tone \"Wire lead\"");

    let noop = ok_result(&post(
        &mut server,
        "rename_library_item",
        json!({ "kind": "tones", "id": copy_id, "name": "Wire lead" }),
    ));
    assert_eq!(noop["changed"], false);
    assert_eq!(noop["summary"], Value::Null);
    assert_eq!(server.app.undo.len(), 3, "the no-op took no snapshot");

    let deleted = ok_result(&post(
        &mut server,
        "delete_library_item",
        json!({ "kind": "tones", "id": copy_id }),
    ));
    assert_eq!(deleted["summary"], "Deleted tone \"Wire lead\"");
    assert_eq!(server.app.undo.len(), 4);
    assert!(
        server
            .app
            .song
            .as_ref()
            .expect("song")
            .libraries
            .tone(copy_id as u32)
            .is_none()
    );

    let response = post(
        &mut server,
        "copy_library_item",
        json!({ "kind": "tones", "id": 999_999 }),
    );
    assert_eq!(response.status, 404, "{response:?}");
    assert_eq!(response.error_code(), "not_found");

    let response = post(&mut server, "add_library_item", json!({ "kind": "bogus" }));
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");
}

#[test]
fn referenced_tone_delete_and_bad_updates_answer_structured_errors() {
    let mut server = started_app();
    let referenced = server.app.song.as_ref().expect("song").generator.melo_tone;

    let response = post(
        &mut server,
        "delete_library_item",
        json!({ "kind": "tones", "id": referenced }),
    );
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");
    assert!(
        response.json()["error"]["message"]
            .as_str()
            .expect("message")
            .contains("used by"),
        "{response:?}"
    );
    assert!(server.app.undo.is_empty() && !server.app.dirty);

    let response = post(
        &mut server,
        "update_tone",
        json!({ "id": referenced, "sustain": 101 }),
    );
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");

    let response = post(
        &mut server,
        "update_preset",
        json!({ "id": 0, "speed": 999 }),
    );
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");

    let current_sustain = server
        .app
        .song
        .as_ref()
        .expect("song")
        .libraries
        .tone(referenced)
        .expect("tone")
        .sustain;
    let updated = ok_result(&post(
        &mut server,
        "update_tone",
        json!({ "id": referenced, "sustain": if current_sustain == 100 { 0 } else { 100 } }),
    ));
    assert_eq!(updated["changed"], true);
    assert_eq!(server.app.undo.len(), 1);
}

#[test]
fn grid_cells_and_chord_lock_apply_over_the_wire() {
    let mut server = started_app();

    let cell = ok_result(&post(
        &mut server,
        "set_bass_cell",
        json!({ "id": 0, "final_row": false, "column": 0, "value": 0 }),
    ));
    assert_eq!(cell["changed"], true);
    let noop = ok_result(&post(
        &mut server,
        "set_bass_cell",
        json!({ "id": 0, "final_row": false, "column": 0, "value": 0 }),
    ));
    assert_eq!(noop["changed"], false);
    assert_eq!(noop["summary"], Value::Null);
    assert_eq!(server.app.undo.len(), 1);

    let rhythm = ok_result(&post(
        &mut server,
        "set_rhythm_cell",
        json!({ "id": 0, "column": 0, "cell": -1 }),
    ));
    assert_eq!(rhythm["cell"], -1);

    // The started app holds a pattern, so chord progressions are locked.
    let response = post(&mut server, "set_chord_bars", json!({ "id": 0, "bars": 4 }));
    assert_eq!(response.status, 403, "{response:?}");
    assert_eq!(response.error_code(), "forbidden");
}

#[test]
fn generate_song_needs_confirm_over_the_pool_then_commits() {
    let mut server = started_app();
    let generator = serde_json::to_value(server.app.song.as_ref().expect("song").generator.clone())
        .expect("generator json");

    let response = post(
        &mut server,
        "generate_song",
        json!({ "generator": generator }),
    );
    assert_eq!(response.status, 409, "{response:?}");
    assert_eq!(response.error_code(), "confirmation_needed");
    assert!(server.app.undo.is_empty() && !server.app.dirty);

    let result = ok_result(&post(
        &mut server,
        "generate_song",
        json!({ "generator": generator, "confirm": true }),
    ));
    assert_eq!(result["summary"], "Generated song");
    assert!(
        result["warnings"].is_array(),
        "warnings always present: {result}"
    );
    assert!(result["patterns"].as_u64().expect("patterns") >= 1);
    assert_eq!(server.app.undo.len(), 1);
    assert!(server.app.dirty);
    assert!(!server.app.song.as_ref().expect("song").patterns.is_empty());
}

#[test]
fn generate_regenerate_rebuild_and_transpose_apply_live() {
    let mut server = started_app();
    let generator = server.app.song.as_ref().expect("song").generator.clone();
    let mut params = serde_json::to_value(&generator).expect("generator json");
    params.as_object_mut().expect("object").remove("seed");
    params.as_object_mut().expect("object").remove("bars");
    let timing = json!({
        "speed": generator.speed,
        "meter": generator.meter,
        "step": generator.step,
    });

    let generated = ok_result(&post(
        &mut server,
        "generate_pattern",
        json!({
            "seed": 42,
            "pattern_chord": generator.chord,
            "pattern_entry": 0,
            "params": params,
            "timing": timing,
        }),
    ));
    assert!(
        generated.get("warnings").is_none(),
        "generate_pattern carries no warnings: {generated}"
    );
    let new_id = generated["pattern_id"].as_u64().expect("pattern id");
    assert_eq!(
        generated["summary"]
            .as_str()
            .expect("summary")
            .starts_with("Generated pattern "),
        true
    );
    assert_eq!(server.app.undo.len(), 1);

    let regenerated = ok_result(&post(
        &mut server,
        "regenerate_pattern",
        json!({ "pattern_id": new_id, "keep_seed": false }),
    ));
    assert_eq!(
        regenerated["summary"],
        json!(format!(
            "Regenerated pattern \"{}\"",
            regenerated["name"].as_str().expect("name")
        ))
    );
    let regenerated_warnings = regenerated["warnings"]
        .as_array()
        .expect("regenerate warnings always present");
    assert!(
        regenerated_warnings.len() <= 1,
        "at most one warning for the regenerated pattern: {regenerated}"
    );

    let rebuilt = ok_result(&post(
        &mut server,
        "rebuild_pattern",
        json!({ "pattern_id": new_id }),
    ));
    assert!(
        rebuilt["summary"]
            .as_str()
            .expect("summary")
            .starts_with("Rebuilt pattern ")
    );
    assert!(
        rebuilt.get("warnings").is_none(),
        "rebuild_pattern carries no warnings: {rebuilt}"
    );

    // Transpose carve-out: dirty but no snapshot.
    let undo_before = server.app.undo.len();
    let transposed = ok_result(&post(
        &mut server,
        "commit_transpose",
        json!({ "transpose": 1, "keep_notes": true, "pattern_id": new_id }),
    ));
    assert_eq!(transposed["changed"], true);
    assert_eq!(
        server.app.undo.len(),
        undo_before,
        "transpose took no snapshot"
    );
    assert!(server.app.dirty);
    assert_eq!(
        server.app.song.as_ref().expect("song").generator.transpose,
        1
    );

    let response = post(
        &mut server,
        "regenerate_pattern",
        json!({ "pattern_id": 999_999 }),
    );
    assert_eq!(response.status, 404, "{response:?}");
    assert_eq!(response.error_code(), "not_found");
}

#[test]
fn reset_library_round_trips_through_the_api() {
    let mut server = started_app();
    let added = ok_result(&post(
        &mut server,
        "add_library_item",
        json!({ "kind": "rhythms" }),
    ));
    let custom_id = added["id"].as_u64().expect("rhythm id") as u32;

    let result = ok_result(&post(&mut server, "reset_library", json!({})));
    assert_eq!(result["summary"], "Reset library to built-ins");
    assert!(
        server
            .app
            .song
            .as_ref()
            .expect("song")
            .libraries
            .rhythm(custom_id)
            .is_some(),
        "custom items survive a reset"
    );
}

#[test]
fn generate_song_with_illegal_density_answers_validation_failed() {
    let mut server = started_app();
    let mut generator =
        serde_json::to_value(server.app.song.as_ref().expect("song").generator.clone())
            .expect("generator json");
    generator["melo_density"] = json!(7);
    let response = post(
        &mut server,
        "generate_song",
        json!({ "generator": generator, "confirm": true }),
    );
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");
    assert!(server.app.undo.is_empty() && !server.app.dirty);
}

#[test]
fn chord_entry_mask_applies_over_the_wire_and_malformed_refuses_before_the_lock() {
    use crate::model::chord::ChordMask;

    let mut server = started_app();
    let (id, index, name, target) = {
        let song = server.app.song.as_ref().expect("song");
        let (chord, entry_index, entry) = song
            .libraries
            .chords
            .iter()
            .find_map(|chord| {
                chord
                    .entries
                    .iter()
                    .enumerate()
                    .find(|(_, entry)| entry.notes.is_some())
                    .map(|(index, entry)| (chord, index, entry))
            })
            .expect("a notes entry");
        let current = entry.notes.expect("notes mask");
        let target = ["109039090209", "209019030909", "212300000000"]
            .into_iter()
            .map(|text| ChordMask::parse(text).expect("literal mask"))
            .find(|candidate| {
                *candidate != current && entry.base.is_none_or(|base| candidate.base_fits(base))
            })
            .expect("a fitting target mask");
        (chord.id, entry_index, chord.name.clone(), target)
    };

    // The started app holds a pattern, so chord progressions are locked —
    // but a malformed mask is rejected at parse, before the lock check.
    for notes in ["123", "209019030904"] {
        let response = post(
            &mut server,
            "set_chord_entry_mask",
            json!({ "id": id, "index": index, "notes": notes }),
        );
        assert_eq!(response.status, 400, "{response:?}");
        assert_eq!(response.error_code(), "validation_failed");
    }
    let response = post(
        &mut server,
        "set_chord_entry_mask",
        json!({ "id": id, "index": index, "notes": target.as_string() }),
    );
    assert_eq!(response.status, 403, "{response:?}");
    assert_eq!(response.error_code(), "forbidden");
    assert!(server.app.undo.is_empty() && !server.app.dirty);

    // Empty the pool (the lock's condition) and apply the whole mask.
    server.app.song.as_mut().expect("song").patterns.clear();
    let result = ok_result(&post(
        &mut server,
        "set_chord_entry_mask",
        json!({ "id": id, "index": index, "notes": target.as_string() }),
    ));
    assert_eq!(result.as_object().expect("object").len(), 2, "{result}");
    assert_eq!(result["changed"], true);
    assert_eq!(
        result["summary"],
        format!("Set mask of entry {index} in chord progression \"{name}\"")
    );
    let stored = server
        .app
        .song
        .as_ref()
        .expect("song")
        .libraries
        .chord(id)
        .expect("chord")
        .entries[index]
        .notes;
    assert_eq!(stored, Some(target));
    assert_eq!(server.app.undo.len(), 1);
    assert!(server.app.dirty);

    let noop = ok_result(&post(
        &mut server,
        "set_chord_entry_mask",
        json!({ "id": id, "index": index, "notes": target.as_string() }),
    ));
    assert_eq!(noop.as_object().expect("object").len(), 2, "{noop}");
    assert_eq!(noop["changed"], false);
    assert_eq!(noop["summary"], Value::Null);
    assert_eq!(server.app.undo.len(), 1, "the no-op took no snapshot");
}

#[test]
fn generate_song_warnings_encode_verbatim_over_the_wire() {
    let mut server = started_app();
    let mut generator = server.app.song.as_ref().expect("song").generator.clone();
    generator.seed = 292;
    let generator = serde_json::to_value(generator).expect("generator json");
    let result = ok_result(&post(
        &mut server,
        "generate_song",
        json!({ "generator": generator, "confirm": true }),
    ));
    assert_eq!(result["summary"], "Generated song");
    assert_eq!(
        result["warnings"],
        json!([
            "pattern 2 (Pattern 3): single-pitch melody",
            "pattern 5 (Pattern 6): melody lane empty",
        ])
    );
}

#[test]
fn generate_song_without_generator_uses_the_stored_block_over_the_wire() {
    // Absent and JSON null both resolve to the stored block, with the
    // same result shape as sending that block explicitly.
    for body in [
        json!({ "confirm": true }),
        json!({ "generator": null, "confirm": true }),
    ] {
        let mut server = started_app();
        server.app.song.as_mut().expect("song").generator.seed = 42;
        let stored =
            serde_json::to_value(server.app.song.as_ref().expect("song").generator.clone())
                .expect("generator json");
        let result = ok_result(&post(&mut server, "generate_song", body));
        assert_eq!(result["summary"], "Generated song");
        let explicit = {
            let mut second = started_app();
            second.app.song.as_mut().expect("song").generator.seed = 42;
            ok_result(&post(
                &mut second,
                "generate_song",
                json!({ "generator": stored, "confirm": true }),
            ))
        };
        for key in ["patterns", "bars", "warnings", "summary"] {
            assert_eq!(result[key], explicit[key], "{key} matches across modes");
        }
        assert_eq!(server.app.undo.len(), 1);
        assert!(server.app.dirty);
        // The stored path commits nothing new: the defaults are the block
        // the generation read.
        let defaults =
            serde_json::to_value(server.app.song.as_ref().expect("song").generator.clone())
                .expect("generator json");
        assert_eq!(defaults, stored);
    }
}

#[test]
fn generate_song_stored_block_validates_like_an_explicit_one_over_the_wire() {
    let mut server = started_app();
    let mut stored =
        serde_json::to_value(server.app.song.as_ref().expect("song").generator.clone())
            .expect("generator json");
    stored["speed"] = json!(100);
    server.app.song.as_mut().expect("song").generator.speed = 100;
    let before = server.app.song.clone();

    let absent = post(&mut server, "generate_song", json!({ "confirm": true }));
    assert_eq!(absent.status, 400, "{absent:?}");
    assert_eq!(absent.error_code(), "validation_failed");

    let explicit = post(
        &mut server,
        "generate_song",
        json!({ "generator": stored, "confirm": true }),
    );
    assert_eq!(explicit.status, 400, "{explicit:?}");
    assert_eq!(explicit.error_code(), "validation_failed");
    assert_eq!(
        absent.json()["error"]["message"],
        explicit.json()["error"]["message"],
        "the same message an explicit block gives"
    );

    assert_eq!(server.app.song, before, "nothing changed");
    assert!(server.app.undo.is_empty() && !server.app.dirty);
}

#[test]
fn generate_song_parse_accepts_absent_and_null_generator_and_rejects_invalid() {
    let mut server = started_app();
    // Absent and null both pass parse and succeed at execution; the seed
    // is pinned so both rounds generate from the same stored block.
    server.app.song.as_mut().expect("song").generator.seed = 42;
    for body in [
        json!({ "confirm": true }),
        json!({ "generator": null, "confirm": true }),
    ] {
        let result = ok_result(&post(&mut server, "generate_song", body));
        assert_eq!(result["summary"], "Generated song");
        assert_eq!(result["bars"], json!(8));
    }
    // A present-but-malformed block keeps today's parse rejection.
    let response = post(
        &mut server,
        "generate_song",
        json!({ "generator": "not a block", "confirm": true }),
    );
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");
    assert!(
        response.json()["error"]["message"]
            .as_str()
            .expect("message")
            .starts_with("generator is invalid: "),
        "{response:?}"
    );
    let snapshots_before = server.app.undo.len();
    let dirty_before = server.app.dirty;
    // A parse rejection executes nothing: no new snapshot, no new dirty mark.
    let response = post(&mut server, "generate_song", json!({ "generator": 5 }));
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(server.app.undo.len(), snapshots_before, "no new snapshot");
    assert_eq!(server.app.dirty, dirty_before, "dirty flag unchanged");
}
