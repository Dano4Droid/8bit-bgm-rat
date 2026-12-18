//! `regenerate_arrangement_slot` wire seams: dry-run/commit response shapes,
//! prospective clone identities and validation failures with no mutation.

use serde_json::json;

use super::StartedApp;
use super::library_generator::{ok_result, post};
use super::started_app;
use crate::model::ids::PatternId;
use crate::model::note::LaneNote;
use crate::model::step::LaneStep;

fn single_pitch_melody(server: &mut StartedApp, id: PatternId, pitch: u8) {
    let pattern = server
        .app
        .song
        .as_mut()
        .expect("song")
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern");
    for step in &mut pattern.steps {
        step.melody = LaneStep {
            note: LaneNote::Rest,
            tone: Some(2),
            volume: Some(3),
            gate: Some(4),
        };
    }
    pattern.steps[0].melody = LaneStep {
        note: LaneNote::Pitch(pitch),
        tone: Some(2),
        volume: Some(3),
        gate: Some(4),
    };
}

#[test]
fn wire_dry_run_and_commit_shapes_for_unique_and_shared_slots() {
    let mut server = started_app();
    let id = server.pattern_id;
    let name = super::pattern_name(&server, id);
    let max_id = server
        .app
        .song
        .as_ref()
        .expect("song")
        .patterns
        .iter()
        .map(|pattern| pattern.id)
        .max()
        .expect("pool");
    single_pitch_melody(&mut server, id, 30);

    // Unique slot: dry run uses source identity and leaves everything alone.
    server.app.song.as_mut().expect("song").arrangement = vec![id];
    let song_before = server.app.song.clone();
    let preview = ok_result(&post(
        &mut server,
        "regenerate_arrangement_slot",
        json!({"slot": 0, "seed": 77, "dry_run": true, "freeze": [1]}),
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
            "seed",
            "slot",
            "source_pattern_id"
        ]
    );
    assert_eq!(preview["slot"], json!(0));
    assert_eq!(preview["source_pattern_id"], json!(id));
    assert_eq!(preview["seed"], json!(77));
    assert_eq!(preview["dry_run"], json!(true));
    assert_eq!(preview["changed"], json!(false));
    assert!(preview.get("summary").is_none(), "{preview}");
    let mut candidate_keys: Vec<&str> = preview["candidate"]
        .as_object()
        .expect("candidate")
        .keys()
        .map(String::as_str)
        .collect();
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
    assert_eq!(preview["candidate"]["melody_onsets"], json!(1));
    assert_eq!(preview["candidate"]["melody_pitches"], json!([30]));
    for lane in ["bass_onsets", "sub_onsets", "drum_onsets"] {
        assert!(
            preview["candidate"][lane].is_u64(),
            "{lane} is always present: {preview}"
        );
    }
    assert_eq!(
        preview["candidate"]["warnings"],
        json!([format!("pattern {id} ({name}): single-pitch melody")])
    );
    assert_eq!(server.app.song, song_before);
    assert!(server.app.undo.is_empty() && !server.app.dirty);

    let commit = ok_result(&post(
        &mut server,
        "regenerate_arrangement_slot",
        json!({"slot": 0, "seed": 77, "freeze": [1]}),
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
            "cloned",
            "keep_seed",
            "name",
            "pattern_id",
            "seed",
            "slot",
            "source_pattern_id",
            "summary",
            "warnings"
        ]
    );
    assert_eq!(commit["slot"], json!(0));
    assert_eq!(commit["pattern_id"], json!(id));
    assert_eq!(commit["source_pattern_id"], json!(id));
    assert_eq!(commit["cloned"], json!(false));
    assert_eq!(commit["name"], json!(name));
    assert_eq!(commit["seed"], json!(77));
    assert_eq!(commit["keep_seed"], json!(false));
    assert_eq!(
        commit["summary"],
        json!(format!(
            "Regenerated pattern \"{name}\" at arrangement slot 0"
        ))
    );
    assert_eq!(commit["warnings"], preview["candidate"]["warnings"]);
    assert_eq!(
        commit["candidate"], preview["candidate"],
        "the commit echoes the candidate the preview promised"
    );
    assert_eq!(server.app.undo.len(), 1);
    assert!(server.app.dirty);

    // Shared slot: dry-run and commit warnings share the prospective identity.
    let mut server = started_app();
    let shared_id = server.pattern_id;
    let shared_name = super::pattern_name(&server, shared_id);
    single_pitch_melody(&mut server, shared_id, 30);
    server.app.song.as_mut().expect("song").arrangement = vec![shared_id, shared_id];
    let before = server.app.song.clone();
    let preview = ok_result(&post(
        &mut server,
        "regenerate_arrangement_slot",
        json!({"slot": 1, "seed": 77, "dry_run": true, "freeze": [1]}),
    ));
    let prospective_id = max_id + 1;
    let prospective_name = format!("{shared_name}*");
    let expected_warning =
        format!("pattern {prospective_id} ({prospective_name}): single-pitch melody");
    assert_eq!(preview["candidate"]["warnings"], json!([expected_warning]));
    assert_eq!(server.app.song, before, "shared dry run clones nothing");
    assert!(server.app.undo.is_empty() && !server.app.dirty);

    let commit = ok_result(&post(
        &mut server,
        "regenerate_arrangement_slot",
        json!({"slot": 1, "seed": 77, "freeze": [1]}),
    ));
    assert_eq!(commit["slot"], json!(1));
    assert_eq!(commit["pattern_id"], json!(prospective_id));
    assert_eq!(commit["source_pattern_id"], json!(shared_id));
    assert_eq!(commit["cloned"], json!(true));
    assert_eq!(commit["name"], json!(prospective_name));
    assert_eq!(commit["seed"], json!(77));
    assert_eq!(commit["keep_seed"], json!(false));
    assert_eq!(commit["warnings"], preview["candidate"]["warnings"]);
    assert_eq!(
        commit["candidate"], preview["candidate"],
        "the shared clone commit echoes the same candidate object"
    );
    assert_eq!(
        commit["summary"],
        json!(format!(
            "Regenerated pattern \"{prospective_name}\" at arrangement slot 1"
        ))
    );
    let song = server.app.song.as_ref().expect("song");
    assert_eq!(song.arrangement, vec![shared_id, prospective_id]);
    assert_eq!(
        song.patterns.len(),
        before.as_ref().expect("song").patterns.len() + 1
    );
    assert_eq!(server.app.undo.len(), 1);
    assert!(server.app.dirty);
}

#[test]
fn wire_invalid_slot_dangling_pattern_and_bad_payloads_mutate_nothing() {
    let mut server = started_app();
    let id = server.pattern_id;
    server.app.song.as_mut().expect("song").arrangement = vec![id];
    let before = server.app.song.clone();
    let response = post(
        &mut server,
        "regenerate_arrangement_slot",
        json!({"slot": 5, "dry_run": true}),
    );
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");
    assert!(
        response.json()["error"]["message"]
            .as_str()
            .expect("message")
            .contains("slot"),
        "{response:?}"
    );
    assert_eq!(server.app.song, before);
    assert!(server.app.undo.is_empty() && !server.app.dirty);

    server.app.song.as_mut().expect("song").arrangement = vec![999_999];
    let dangling_before = server.app.song.clone();
    let response = post(
        &mut server,
        "regenerate_arrangement_slot",
        json!({"slot": 0, "dry_run": true}),
    );
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");
    let message = response.json()["error"]["message"]
        .as_str()
        .expect("message")
        .to_owned();
    assert!(message.contains("slot"), "{message}");
    assert!(message.contains("999999"), "{message}");
    assert_eq!(server.app.song, dangling_before);
    assert!(server.app.undo.is_empty() && !server.app.dirty);

    server.app.song.as_mut().expect("song").arrangement = vec![id];
    let payload_before = server.app.song.clone();
    for (body, needle) in [
        (
            json!({"slot": 0, "overrides": {"bass": 999_999}}),
            "overrides.bass",
        ),
        (json!({"slot": 0, "freeze": ["melody", 1]}), "freeze"),
    ] {
        let response = post(&mut server, "regenerate_arrangement_slot", body.clone());
        assert_eq!(response.status, 400, "{body}: {response:?}");
        assert_eq!(response.error_code(), "validation_failed");
        assert!(
            response.json()["error"]["message"]
                .as_str()
                .expect("message")
                .contains(needle),
            "{body}: {response:?}"
        );
        assert_eq!(server.app.song, payload_before);
        assert!(server.app.undo.is_empty() && !server.app.dirty);
    }
}
