//! Sidecar store tests: schema strictness, atomic persistence, and the
//! move/remove lifecycle, all in temp dirs. (Timestamp calendar edges
//! live with the formatter in `crate::ui::chat::timestamp`.)

use std::fs;

use serde_json::json;
use tempfile::TempDir;

use super::*;
use crate::ui::chat::session::SessionState;
use crate::ui::chat::state::{HistoryEntry, HistoryKind};
use crate::ui::chat::timestamp::parse_timestamp;

fn entry(kind: HistoryKind, text: &str, timestamp: &str) -> HistoryEntry {
    HistoryEntry {
        kind,
        text: text.to_owned(),
        timestamp: timestamp.to_owned(),
    }
}

fn sample_entries() -> Vec<HistoryEntry> {
    vec![
        entry(HistoryKind::Prompt, "make it sad", "2026-12-16T10:00:00Z"),
        entry(
            HistoryKind::Operation,
            "Set tempo 120",
            "2026-12-16T10:00:05Z",
        ),
        entry(HistoryKind::Reply, "Done deal", "2026-12-16T10:00:09Z"),
    ]
}

fn kinds_and_texts(entries: &[HistoryEntry]) -> Vec<(HistoryKind, String, String)> {
    entries
        .iter()
        .map(|entry| (entry.kind, entry.text.clone(), entry.timestamp.clone()))
        .collect()
}

const STORED_SESSION_ID: &str = "123e4567-e89b-42d3-a456-426614174000";

fn stored_session() -> SessionState {
    SessionState {
        id: STORED_SESSION_ID.to_owned(),
        disabled: true,
    }
}

#[test]
fn schema_round_trips_through_json_with_the_documented_shape() {
    let session = stored_session();
    let value = to_json(&sample_entries(), &session);
    assert_eq!(value["version"], 1);
    assert_eq!(value["omp_session_id"], STORED_SESSION_ID);
    assert_eq!(value["session_disabled"], true);
    let entries = value["entries"].as_array().expect("entries array");
    assert_eq!(entries[0]["kind"], "prompt");
    assert_eq!(entries[0]["text"], "make it sad");
    assert_eq!(entries[1]["kind"], "operation");
    assert_eq!(entries[1]["summary"], "Set tempo 120");
    assert!(entries[1].get("text").is_none(), "operation uses summary");
    assert_eq!(entries[2]["kind"], "reply");
    assert_eq!(entries[2]["text"], "Done deal");
    for entry in entries {
        let timestamp = entry["timestamp"].as_str().expect("timestamp string");
        assert!(parse_timestamp(timestamp).is_some(), "{timestamp}");
    }

    let text = serde_json::to_string_pretty(&value).expect("serializes");
    let parsed = parse(&text).expect("parses back");
    assert_eq!(
        kinds_and_texts(&parsed.entries),
        kinds_and_texts(&sample_entries())
    );
    assert_eq!(parsed.session, session);
}

#[test]
fn session_fields_default_when_missing_and_accept_any_canonical_uuid() {
    // A pre-feature sidecar (no session fields) loads enabled with a
    // fresh canonical v4-layout UUID in memory.
    let parsed = parse(r#"{"version":1,"entries":[]}"#).expect("missing fields default");
    assert!(!parsed.session.disabled, "missing disabled means enabled");
    let id = &parsed.session.id;
    assert_eq!(id.len(), 36, "canonical length: {id}");
    assert!(crate::ui::chat::session::is_canonical_uuid(id), "{id}");
    assert_eq!(&id[14..15], "4", "generated ids use v4 layout: {id}");
    assert!(
        ["8", "9", "a", "b"].contains(&&id[19..20]),
        "generated ids set variant bits: {id}"
    );
    let again = parse(r#"{"version":1,"entries":[]}"#).expect("parses again");
    assert_ne!(
        again.session.id, parsed.session.id,
        "each load generates fresh"
    );

    // Validation is format-only: a canonical id with non-v4 nibbles is
    // accepted verbatim (pasted omp ids are not necessarily v4).
    let parsed = parse(
        r#"{"version":1,"omp_session_id":"00000000-0000-0000-0000-000000000000","entries":[]}"#,
    )
    .expect("non-v4 canonical id accepted");
    assert_eq!(parsed.session.id, "00000000-0000-0000-0000-000000000000");
    assert!(!parsed.session.disabled);
}

#[test]
fn schema_rejects_everything_outside_version_1() {
    let malformed = [
        "not json".to_owned(),
        "[]".to_owned(),
        "{}".to_owned(),
        r#"{"version":2,"entries":[]}"#.to_owned(),
        r#"{"version":"1","entries":[]}"#.to_owned(),
        r#"{"version":1.5,"entries":[]}"#.to_owned(),
        r#"{"version":1}"#.to_owned(),
        r#"{"entries":[]}"#.to_owned(),
        r#"{"version":1,"entries":{}}"#.to_owned(),
        r#"{"version":1,"entries":[{"kind":"note","text":"x","timestamp":"2024-01-01T00:00:00Z"}]}"#
            .to_owned(),
        r#"{"version":1,"entries":[{"kind":"prompt","text":"x"}]}"#.to_owned(),
        r#"{"version":1,"entries":[{"kind":"prompt","text":"x","timestamp":"yesterday"}]}"#
            .to_owned(),
        r#"{"version":1,"entries":[{"kind":"prompt","timestamp":"2024-01-01T00:00:00Z"}]}"#
            .to_owned(),
        r#"{"version":1,"entries":[{"kind":"prompt","summary":"x","timestamp":"2024-01-01T00:00:00Z"}]}"#
            .to_owned(),
        r#"{"version":1,"entries":[{"kind":"operation","text":"x","timestamp":"2024-01-01T00:00:00Z"}]}"#
            .to_owned(),
        r#"{"version":1,"entries":[{"kind":"reply","text":"  ","timestamp":"2024-01-01T00:00:00Z"}]}"#
            .to_owned(),
        r#"{"version":1,"entries":["prompt"]}"#.to_owned(),
        r#"{"version":1,"omp_session_id":"not-a-uuid","entries":[]}"#.to_owned(),
        r#"{"version":1,"omp_session_id":"123E4567-E89B-42D3-A456-426614174000","entries":[]}"#
            .to_owned(),
        r#"{"version":1,"omp_session_id":"123e4567e89b42d3a456426614174000","entries":[]}"#
            .to_owned(),
        r#"{"version":1,"omp_session_id":42,"entries":[]}"#.to_owned(),
        r#"{"version":1,"omp_session_id":null,"entries":[]}"#.to_owned(),
        r#"{"version":1,"session_disabled":"yes","entries":[]}"#.to_owned(),
        r#"{"version":1,"session_disabled":1,"entries":[]}"#.to_owned(),
    ];
    for text in &malformed {
        assert!(parse(text).is_err(), "must reject: {text}");
    }
    // The minimal valid document is an empty history.
    assert_eq!(
        parse(r#"{"version":1,"entries":[]}"#)
            .expect("empty ok")
            .entries
            .len(),
        0
    );
    // Built with serde_json so the float-version case is covered by construction too.
    let float_version = json!({ "version": 1.0, "entries": [] }).to_string();
    assert!(parse(&float_version).is_err(), "{float_version}");
}

#[test]
fn schema_ignores_unknown_extra_fields_within_version_1() {
    // Forward tolerance: fields this build does not know must not turn a
    // hand-edited or newer-minor sidecar into a malformed block; the
    // documented fields still have to be present and valid (covered by
    // the rejection test above).
    let text = r#"{"version":1,"app":"future","entries":[
      {"kind":"prompt","text":"hi","timestamp":"2024-01-01T00:00:00Z","edited":true}
    ]}"#;
    let parsed = parse(text).expect("extra fields tolerated");
    assert_eq!(
        kinds_and_texts(&parsed.entries),
        [(
            HistoryKind::Prompt,
            "hi".to_owned(),
            "2024-01-01T00:00:00Z".to_owned()
        )]
    );
}

#[test]
fn save_load_round_trip_is_atomic_and_leaves_no_temp_file() {
    let directory = TempDir::new().expect("tempdir");
    let entries = sample_entries();
    let session = stored_session();
    save(directory.path(), "Song", &entries, &session).expect("saves");

    let path = sidecar_path(directory.path(), "Song");
    assert_eq!(path.file_name().unwrap(), "Song.bgmrat-chat");
    assert!(path.is_file());
    assert!(
        !directory.path().join("Song.bgmrat-chat.tmp").exists(),
        "temp file renamed away"
    );
    let raw = fs::read_to_string(&path).expect("plain UTF-8 JSON");
    let value: serde_json::Value = serde_json::from_str(&raw).expect("parseable");
    assert_eq!(value["version"], 1);

    match load(directory.path(), "Song") {
        LoadOutcome::Loaded(loaded) => {
            assert_eq!(kinds_and_texts(&loaded.entries), kinds_and_texts(&entries));
            assert_eq!(loaded.session, session, "session fields round-trip");
        }
        other => panic!("expected Loaded, got {other:?}"),
    }

    // A second save replaces the whole history (append model: the caller
    // saves the full vector each time).
    let mut grown = entries.clone();
    grown.push(entry(HistoryKind::Reply, "again", "2026-12-16T10:01:00Z"));
    save(directory.path(), "Song", &grown, &session).expect("second save");
    match load(directory.path(), "Song") {
        LoadOutcome::Loaded(loaded) => assert_eq!(loaded.entries.len(), 4),
        other => panic!("expected Loaded(len 4), got {other:?}"),
    }
    assert!(
        !directory.path().join("Song.bgmrat-chat.tmp").exists(),
        "still no temp file"
    );
}

#[test]
fn missing_sidecar_loads_as_missing_and_remove_is_idempotent() {
    let directory = TempDir::new().expect("tempdir");
    assert!(matches!(
        load(directory.path(), "Nope"),
        LoadOutcome::Missing
    ));
    assert!(!exists(directory.path(), "Nope"));
    remove(directory.path(), "Nope").expect("removing a missing sidecar is Ok");

    save(
        directory.path(),
        "Song",
        &sample_entries(),
        &SessionState::fresh(),
    )
    .expect("saves");
    assert!(exists(directory.path(), "Song"));
    remove(directory.path(), "Song").expect("removes");
    assert!(!exists(directory.path(), "Song"));
    assert!(matches!(
        load(directory.path(), "Song"),
        LoadOutcome::Missing
    ));
}

#[test]
fn malformed_sidecar_is_reported_and_its_bytes_are_preserved() {
    let directory = TempDir::new().expect("tempdir");
    let path = sidecar_path(directory.path(), "Song");
    fs::write(&path, b"{not json").expect("seed garbage");
    match load(directory.path(), "Song") {
        LoadOutcome::Malformed(message) => {
            assert!(!message.is_empty(), "malformed carries a reason");
        }
        other => panic!("expected Malformed, got {other:?}"),
    }
    assert_eq!(
        fs::read(&path).expect("file still there"),
        b"{not json",
        "load never overwrites a malformed file"
    );

    // Invalid UTF-8 is malformed too, and equally preserved.
    fs::write(&path, [0xff, 0xfe, 0x00]).expect("seed non-UTF8");
    assert!(matches!(
        load(directory.path(), "Song"),
        LoadOutcome::Malformed(_)
    ));
    assert_eq!(
        fs::read(&path).expect("file still there"),
        [0xff, 0xfe, 0x00]
    );
}

#[test]
fn move_sidecar_transfers_replaces_and_cleans_up() {
    let directory = TempDir::new().expect("tempdir");
    let session = stored_session();
    save(directory.path(), "Old", &sample_entries(), &session).expect("seed old");
    move_sidecar(directory.path(), "Old", "New").expect("moves");
    assert!(!exists(directory.path(), "Old"), "source gone");
    match load(directory.path(), "New") {
        LoadOutcome::Loaded(loaded) => {
            assert_eq!(loaded.entries.len(), 3);
            assert_eq!(loaded.session, session, "session fields move with the file");
        }
        other => panic!("expected Loaded at target, got {other:?}"),
    }

    // Moving onto a name with a stale sidecar replaces it.
    save(
        directory.path(),
        "Other",
        &[entry(HistoryKind::Prompt, "stale", "2026-12-16T11:00:00Z")],
        &SessionState::fresh(),
    )
    .expect("seed target");
    move_sidecar(directory.path(), "New", "Other").expect("replaces target");
    match load(directory.path(), "Other") {
        LoadOutcome::Loaded(loaded) => {
            assert_eq!(
                loaded.entries.len(),
                3,
                "source history won over stale target"
            );
            assert_eq!(loaded.session, session);
        }
        other => panic!("expected Loaded, got {other:?}"),
    }

    // A song with no sidecar leaves no stale target sidecar behind.
    move_sidecar(directory.path(), "Ghost", "Other").expect("missing source cleans target");
    assert!(!exists(directory.path(), "Other"));

    // A case-only rename is the same file on the workspace filesystem:
    // nothing moves and nothing is lost.
    save(
        directory.path(),
        "CaseSong",
        &sample_entries(),
        &SessionState::fresh(),
    )
    .expect("seed case song");
    move_sidecar(directory.path(), "CaseSong", "casesong").expect("case-only move is a no-op");
    assert!(exists(directory.path(), "CaseSong"), "file intact");
}
