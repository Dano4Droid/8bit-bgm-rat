//! Partial generator updates (`update_generator`, ticket 05) over
//! real loopback TLS: partial application with the exact result
//! shape, the `preset` triple-state, and parse rejections that name
//! the offending field.

use serde_json::{Value, json};

use super::library_generator::{ok_result, post};
use super::started_app;

#[test]
fn update_generator_applies_partially_over_the_wire_with_exact_result_shape() {
    let mut server = started_app();
    let mut expected =
        serde_json::to_value(server.app.song.as_ref().expect("song").generator.clone())
            .expect("generator json");
    let target_speed = if expected["speed"] == json!(240) {
        216
    } else {
        240
    };
    expected["speed"] = json!(target_speed);

    let result = ok_result(&post(
        &mut server,
        "update_generator",
        json!({ "speed": target_speed }),
    ));
    assert_eq!(result.as_object().expect("object").len(), 3, "{result}");
    assert_eq!(result["changed"], true);
    assert_eq!(result["summary"], "Updated generator");
    assert_eq!(
        result["generator"], expected,
        "only the named field moved; the full block nests under generator"
    );
    assert_eq!(server.app.undo.len(), 1, "exactly one snapshot");
    assert!(server.app.dirty);

    // An empty payload and an all-identical one are reported no-ops.
    for body in [json!({}), json!({ "speed": target_speed })] {
        let noop = ok_result(&post(&mut server, "update_generator", body));
        assert_eq!(noop.as_object().expect("object").len(), 3, "{noop}");
        assert_eq!(noop["changed"], false);
        assert_eq!(noop["summary"], Value::Null);
        assert_eq!(noop["generator"], expected);
    }
    assert_eq!(server.app.undo.len(), 1, "no-ops take no snapshot");

    // `preset` is triple-state over the wire, and naming another
    // field never auto-clears it.
    let preset_id = server
        .app
        .song
        .as_ref()
        .expect("song")
        .libraries
        .presets
        .first()
        .expect("a preset")
        .id;
    server.app.song.as_mut().expect("song").generator.preset = None;
    let result = ok_result(&post(
        &mut server,
        "update_generator",
        json!({ "preset": preset_id }),
    ));
    assert_eq!(result["changed"], true);
    assert_eq!(result["generator"]["preset"], json!(preset_id));

    let other_speed = if target_speed == 240 { 216 } else { 240 };
    let result = ok_result(&post(
        &mut server,
        "update_generator",
        json!({ "speed": other_speed }),
    ));
    assert_eq!(
        result["generator"]["preset"],
        json!(preset_id),
        "a present non-preset field does not auto-clear preset"
    );

    let result = ok_result(&post(
        &mut server,
        "update_generator",
        json!({ "preset": null }),
    ));
    assert_eq!(result["changed"], true);
    assert_eq!(result["generator"]["preset"], Value::Null);
}

#[test]
fn update_generator_parse_rejections_name_the_field_and_change_nothing() {
    let mut server = started_app();
    let cases: Vec<(Value, &str)> = vec![
        (json!({ "meter": { "num": 4 } }), "meter"),
        (json!({ "layout": { "sub": true } }), "layout"),
        (json!({ "share_identical": "yes" }), "share_identical"),
        (json!({ "melo_use16": 1 }), "melo_use16"),
        (json!({ "speed": 200 }), "speed"),
        (json!({ "transpose": "up" }), "transpose"),
    ];
    for (body, token) in cases {
        let response = post(&mut server, "update_generator", body);
        assert_eq!(response.status, 400, "{response:?}");
        assert_eq!(response.error_code(), "validation_failed");
        let message = response.json()["error"]["message"]
            .as_str()
            .expect("error message")
            .to_owned();
        assert!(message.contains(token), "{token} named: {message}");
    }
    assert!(server.app.undo.is_empty() && !server.app.dirty);

    // Null on a non-preset field means unchanged.
    let result = ok_result(&post(
        &mut server,
        "update_generator",
        json!({ "speed": null, "seed": null }),
    ));
    assert_eq!(result["changed"], false);
    assert!(server.app.undo.is_empty() && !server.app.dirty);
}
