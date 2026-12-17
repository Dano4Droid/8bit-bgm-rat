//! `get_song` pattern `chord` over the wire: lowest-loc span decoding with
//! base/derived root, out-of-order spans, null only without spans, and
//! encoding-time-only isolation from the model and file spelling.

use serde_json::{Value, json};

use super::library_generator::{ok_result, post};
use super::started_app;
use crate::model::chord::{ChordMask, ChordSpan};

fn span(loc: u8, text: &str, base: Option<u8>) -> ChordSpan {
    ChordSpan {
        loc,
        notes: ChordMask::parse(text).expect("literal mask parses"),
        base,
    }
}

fn without_pattern_chords(mut document: Value) -> Value {
    for pattern in document["patterns"].as_array_mut().expect("patterns array") {
        pattern
            .as_object_mut()
            .expect("pattern object")
            .remove("chord");
    }
    document
}

#[test]
fn get_song_pattern_chord_decodes_the_lowest_loc_span_without_model_changes() {
    let mut server = started_app();
    let id = server.pattern_id;
    let first_model = {
        let song = server.app.song.as_mut().expect("open song");
        let template = song.patterns[0].clone();
        let mut second = template.clone();
        second.id = id + 1;
        second.name = "Bass".to_owned();
        second.chord_spans = vec![span(0, "102001000309", None)];
        let mut third = template.clone();
        third.id = id + 2;
        third.name = "Empty".to_owned();
        third.chord_spans.clear();
        // Out-of-order spans: loc 8 comes first in the array, but the
        // explicit base on loc 0's C-major mask makes the lowest-loc chord A.
        song.patterns[0].chord_spans = vec![
            span(8, "109039090209", None),
            span(0, "209019030909", Some(9)),
        ];
        song.patterns.push(second);
        song.patterns.push(third);
        serde_json::to_value(&*song).expect("model json")
    };
    assert!(
        first_model["patterns"][0].get("chord").is_none(),
        "model serialization has no derived chord: {first_model}"
    );
    let model_before =
        serde_json::to_value(server.app.song.as_ref().expect("open song")).expect("model json");

    let result = ok_result(&post(&mut server, "get_song", json!({})));
    assert!(result.get("summary").is_none(), "read carries no summary");
    let patterns = result["document"]["patterns"]
        .as_array()
        .expect("patterns array");
    assert_eq!(patterns[0]["chord"], json!("A"), "lowest loc with base");
    assert_eq!(
        patterns[0]["chord_spans"].as_array().expect("spans").len(),
        2,
        "raw spans stay in the document"
    );
    assert_eq!(patterns[1]["chord"], json!("Dm7"), "derived root");
    assert_eq!(patterns[2]["chord"], Value::Null, "null only with no spans");
    assert_eq!(result["dirty"], false);
    assert!(server.app.undo.is_empty() && !server.app.dirty);

    // Every other document field, including embedded libraries, and the
    // serialized model stay unchanged.
    let live_document =
        serde_json::to_value(server.app.song.as_ref().expect("open song")).expect("model json");
    assert_eq!(
        without_pattern_chords(result["document"].clone()),
        live_document
    );
    assert_eq!(result["document"]["libraries"], live_document["libraries"]);
    let model_after =
        serde_json::to_value(server.app.song.as_ref().expect("open song")).expect("model json");
    assert_eq!(model_after, model_before, "get_song mutates nothing");
    for pattern in model_after["patterns"].as_array().expect("model patterns") {
        assert!(
            pattern.get("chord").is_none(),
            "derived chord never reaches the model or song file spelling: {pattern}"
        );
    }

    // Clearing every span flips the same pattern to null.
    {
        let song = server.app.song.as_mut().expect("open song");
        song.patterns[0].chord_spans.clear();
    }
    let result = ok_result(&post(&mut server, "get_song", json!({})));
    assert_eq!(result["document"]["patterns"][0]["chord"], Value::Null);
}
