//! Ticket 02 over the HTTPS API seam: bulk `create_chord_progression`
//! parse rejections precede the chord lock, operation validation runs
//! after it, and a success returns the shared library-item-added shape.

use serde_json::{Value, json};

use super::{HttpResponse, StartedApp, TestRequest, exchange, started_app};
use crate::model::chord::{ChordEntry, ChordMask};
use crate::ui::library::LOCKED_MESSAGE;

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

fn mask(text: &str) -> ChordMask {
    ChordMask::parse(text).expect("literal mask")
}

fn chord_entries(server: &StartedApp) -> Vec<crate::model::chord::Chord> {
    server
        .app
        .song
        .as_ref()
        .expect("song")
        .libraries
        .chords
        .clone()
}

#[test]
fn create_succeeds_over_the_wire_after_unlocking_and_ignores_unknown_fields() {
    let mut server = started_app();
    let before = chord_entries(&server);
    let valid = json!({
        "name": "My Progression",
        "bars": 3,
        "entries": [
            { "loc": 0, "notes": "209019030909" },
            { "loc": 16, "repeat": 0 },
            { "loc": 32, "notes": "212300000000" }
        ]
    });

    let locked = post(&mut server, "create_chord_progression", valid.clone());
    assert_eq!(locked.status, 403, "{locked:?}");
    assert_eq!(locked.error_code(), "forbidden");
    assert_eq!(
        locked.json()["error"]["message"],
        json!(LOCKED_MESSAGE),
        "{locked:?}"
    );
    assert_eq!(chord_entries(&server), before);
    assert!(server.app.undo.is_empty() && !server.app.dirty);

    // The lock precedes operation validation once parsing succeeds.
    for payload in [
        json!({ "name": "x", "bars": 0, "entries": [] }),
        json!({ "name": "x", "bars": 2, "entries": [{ "loc": 16, "notes": "200909000000" }] }),
    ] {
        let response = post(&mut server, "create_chord_progression", payload);
        assert_eq!(response.status, 403, "{response:?}");
        assert_eq!(response.error_code(), "forbidden");
    }
    assert_eq!(chord_entries(&server), before);

    // Empty the pool: the lock's condition.
    server.app.song.as_mut().expect("song").patterns.clear();
    let floor = server.app.builtin.chords.len().saturating_sub(1) as u32;
    let expected_id = before
        .iter()
        .map(|chord| chord.id)
        .max()
        .unwrap_or(floor)
        .max(floor)
        + 1;
    let expected_index = before.len();
    let payload = json!({
        "id": 999,
        "name": "My Progression",
        "bars": 3,
        "ignore_me": true,
        "entries": [
            { "loc": 0, "notes": "209019030909", "base": 0, "extra": 1 },
            { "loc": 16, "repeat": 0, "base": 0 },
            { "loc": 32, "notes": "212300000000" }
        ]
    });
    let result = ok_result(&post(&mut server, "create_chord_progression", payload));
    assert_eq!(
        result,
        json!({
            "kind": "chords",
            "id": expected_id,
            "name": "My Progression",
            "index": expected_index,
            "summary": "Added chord progression \"My Progression\""
        })
    );
    assert_eq!(result.as_object().expect("object").len(), 5);

    let stored = server
        .app
        .song
        .as_ref()
        .expect("song")
        .libraries
        .chord(expected_id)
        .expect("stored progression");
    assert_eq!(stored.name, "My Progression");
    assert_eq!(stored.bars, 3);
    assert_eq!(
        stored.entries,
        vec![
            ChordEntry::notes(0, mask("209019030909"), None),
            ChordEntry::repeat(16, 0),
            ChordEntry::notes(32, mask("212300000000"), None),
        ],
        "unknown entry fields including base are ignored"
    );
    assert_eq!(server.app.undo.len(), 1, "exactly one snapshot");
    assert!(server.app.dirty);

    let second = ok_result(&post(
        &mut server,
        "create_chord_progression",
        json!({
            "name": "",
            "bars": 1,
            "entries": [{ "loc": 0, "notes": "209019030909" }]
        }),
    ));
    assert_eq!(second["id"], json!(expected_id + 1));
    assert_eq!(second["index"], json!(expected_index + 1));
    assert_eq!(second["name"], json!(""));
    assert_eq!(second["summary"], json!("Added chord progression \"\""));
    assert_eq!(server.app.undo.len(), 2);
}

#[test]
fn parse_rejections_run_before_the_chord_lock() {
    let mut server = started_app();
    assert!(
        !server.app.song.as_ref().expect("song").patterns.is_empty(),
        "fixture is locked"
    );
    let before = chord_entries(&server);
    let good_entry = json!({ "loc": 0, "notes": "209019030909" });
    let cases: Vec<(&str, Value)> = vec![
        (
            "missing name",
            json!({ "bars": 2, "entries": [good_entry] }),
        ),
        (
            "non-string name",
            json!({ "name": 7, "bars": 2, "entries": [good_entry] }),
        ),
        (
            "null name",
            json!({ "name": null, "bars": 2, "entries": [good_entry] }),
        ),
        (
            "missing bars",
            json!({ "name": "X", "entries": [good_entry] }),
        ),
        (
            "string bars",
            json!({ "name": "X", "bars": "2", "entries": [good_entry] }),
        ),
        (
            "negative bars",
            json!({ "name": "X", "bars": -1, "entries": [good_entry] }),
        ),
        (
            "fractional bars",
            json!({ "name": "X", "bars": 2.5, "entries": [good_entry] }),
        ),
        (
            "bars past u16",
            json!({ "name": "X", "bars": 70000, "entries": [good_entry] }),
        ),
        ("missing entries", json!({ "name": "X", "bars": 2 })),
        (
            "non-array entries",
            json!({ "name": "X", "bars": 2, "entries": {} }),
        ),
        (
            "entry not object",
            json!({ "name": "X", "bars": 2, "entries": [1] }),
        ),
        (
            "missing loc",
            json!({ "name": "X", "bars": 2, "entries": [{ "notes": "209019030909" }] }),
        ),
        (
            "non-integer loc",
            json!({ "name": "X", "bars": 2, "entries": [{ "loc": "0", "notes": "209019030909" }] }),
        ),
        (
            "negative loc",
            json!({ "name": "X", "bars": 2, "entries": [{ "loc": -1, "notes": "209019030909" }] }),
        ),
        (
            "loc past u16",
            json!({ "name": "X", "bars": 2, "entries": [{ "loc": 65536, "notes": "209019030909" }] }),
        ),
        (
            "short mask",
            json!({ "name": "X", "bars": 2, "entries": [{ "loc": 0, "notes": "209" }] }),
        ),
        (
            "mask bad digit",
            json!({ "name": "X", "bars": 2, "entries": [{ "loc": 0, "notes": "20901903090x" }] }),
        ),
        (
            "non-string notes",
            json!({ "name": "X", "bars": 2, "entries": [{ "loc": 0, "notes": 123 }] }),
        ),
        (
            "null notes",
            json!({ "name": "X", "bars": 2, "entries": [{ "loc": 0, "notes": null }] }),
        ),
        (
            "non-integer repeat",
            json!({ "name": "X", "bars": 2, "entries": [{ "loc": 0, "repeat": "0" }] }),
        ),
        (
            "negative repeat",
            json!({ "name": "X", "bars": 2, "entries": [{ "loc": 0, "repeat": -1 }] }),
        ),
        (
            "fractional repeat",
            json!({ "name": "X", "bars": 2, "entries": [{ "loc": 0, "repeat": 1.5 }] }),
        ),
        (
            "null repeat",
            json!({ "name": "X", "bars": 2, "entries": [{ "loc": 0, "repeat": null }] }),
        ),
        (
            "both notes and repeat",
            json!({ "name": "X", "bars": 2, "entries": [{ "loc": 0, "notes": "209019030909", "repeat": 0 }] }),
        ),
        (
            "neither notes nor repeat",
            json!({ "name": "X", "bars": 2, "entries": [{ "loc": 0 }] }),
        ),
    ];

    for (label, payload) in cases {
        let response = post(&mut server, "create_chord_progression", payload);
        assert_eq!(response.status, 400, "{label}: {response:?}");
        assert_eq!(
            response.error_code(),
            "validation_failed",
            "{label}: {response:?}"
        );
    }
    assert_eq!(
        chord_entries(&server),
        before,
        "parse rejections create nothing"
    );
    assert!(server.app.undo.is_empty() && !server.app.dirty);
}

#[test]
fn operation_validation_errors_name_bars_or_entry_index_and_create_nothing() {
    let mut server = started_app();
    server.app.song.as_mut().expect("song").patterns.clear();
    let before = chord_entries(&server);
    let cases: Vec<(&str, Value, Vec<&str>)> = vec![
        (
            "bars zero",
            json!({ "name": "X", "bars": 0, "entries": [{ "loc": 0, "notes": "209019030909" }] }),
            vec!["bars", "1..=256"],
        ),
        (
            "bars high",
            json!({ "name": "X", "bars": 257, "entries": [{ "loc": 0, "notes": "209019030909" }] }),
            vec!["bars", "1..=256"],
        ),
        (
            "empty entries",
            json!({ "name": "X", "bars": 2, "entries": [] }),
            vec!["entries", "at least one"],
        ),
        (
            "unordered locs",
            json!({
                "name": "X",
                "bars": 2,
                "entries": [
                    { "loc": 16, "notes": "209019030909" },
                    { "loc": 8, "notes": "209019030909" }
                ]
            }),
            vec!["entry 1", "loc 8", "greater than"],
        ),
        (
            "duplicate loc",
            json!({
                "name": "X",
                "bars": 2,
                "entries": [
                    { "loc": 16, "notes": "209019030909" },
                    { "loc": 16, "notes": "209019030909" }
                ]
            }),
            vec!["entry 1", "loc 16", "greater than"],
        ),
        (
            "loc outside progression",
            json!({ "name": "X", "bars": 1, "entries": [{ "loc": 16, "notes": "209019030909" }] }),
            vec!["entry 0", "loc 16", "outside"],
        ),
        (
            "mask without required or tone",
            json!({ "name": "X", "bars": 1, "entries": [{ "loc": 0, "notes": "200909000000" }] }),
            vec!["entry 0", "no 1 or 3 cell"],
        ),
        (
            "repeat target not earlier",
            json!({
                "name": "X",
                "bars": 2,
                "entries": [
                    { "loc": 0, "notes": "209019030909" },
                    { "loc": 16, "repeat": 1 }
                ]
            }),
            vec!["entry 1", "repeat target 1", "earlier"],
        ),
        (
            "repeat span mismatch",
            json!({
                "name": "X",
                "bars": 4,
                "entries": [
                    { "loc": 0, "notes": "209019030909" },
                    { "loc": 16, "repeat": 0 },
                    { "loc": 48, "notes": "209019030909" }
                ]
            }),
            vec!["entry 1", "repeat target 0", "whole-bar span"],
        ),
    ];

    for (label, payload, needles) in cases {
        let response = post(&mut server, "create_chord_progression", payload);
        assert_eq!(response.status, 400, "{label}: {response:?}");
        assert_eq!(
            response.error_code(),
            "validation_failed",
            "{label}: {response:?}"
        );
        let message = response.json()["error"]["message"]
            .as_str()
            .expect("message")
            .to_owned();
        for needle in needles {
            assert!(
                message.contains(needle),
                "{label}: {message:?} must contain {needle:?}"
            );
        }
    }
    assert_eq!(
        chord_entries(&server),
        before,
        "validation rejections create nothing"
    );
    assert!(server.app.undo.is_empty() && !server.app.dirty);
}
