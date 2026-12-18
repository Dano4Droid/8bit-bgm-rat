//! `generate_song` over real loopback TLS: confirm-over-pool, explicit
//! and stored-block paths, validation parity, and warning encoding.

use serde_json::json;

use super::library_generator::{ok_result, post};
use super::started_app;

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
