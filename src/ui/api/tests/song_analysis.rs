//! `analyze_song` over real loopback TLS: the four-section result, the exact
//! shared duration object, and side-effect freedom.

use serde_json::json;

use super::library_generator::{ok_result, post};
use super::started_app;
use crate::model::chord::{ChordMask, ChordSpan};
use crate::model::layout::Layout;
use crate::model::note::LaneNote;
use crate::model::song::{GeneratorParams, PatternOrigin, RowChoice};
use crate::model::step::Meter;

#[test]
fn analyze_song_encodes_all_four_sections_without_side_effects() {
    let mut server = started_app();
    let id = server.pattern_id;
    let generator = server.app.song.as_ref().expect("song").generator.clone();
    {
        let song = server.app.song.as_mut().expect("song");
        song.generator.speed = 240;
        song.generator.step = 16;
        song.generator.meter = Meter { num: 4, den: 4 };
        song.arrangement = vec![id, id];
        song.playback.play_start = 0;
        song.playback.play_end = 1;
        song.playback.looping = true;
        let pattern = &mut song.patterns[0];
        pattern.chord_spans = vec![ChordSpan {
            loc: 0,
            notes: ChordMask::parse("109039090209").expect("mask"),
            base: None,
        }];
        for (step, note) in [
            (0, LaneNote::Pitch(30)),
            (1, LaneNote::Pitch(32)),
            (2, LaneNote::Pitch(34)),
            (8, LaneNote::Pitch(36)),
        ] {
            pattern.steps[step].melody.note = note;
        }
        let mut params = GeneratorParams::from(&generator);
        params.layout = Layout::DRUMS;
        pattern.origin = Some(PatternOrigin {
            seed: 42,
            params,
            bass_row: RowChoice::Basic,
            drums_row: RowChoice::Final,
            entries: Vec::new(),
        });
    }
    server.app.mark_edited();
    server.app.dirty = false;

    let analysis = ok_result(&post(&mut server, "analyze_song", json!({})));
    assert!(analysis.get("summary").is_none(), "{analysis}");

    let duration = ok_result(&post(&mut server, "get_song_duration", json!({})));
    assert_eq!(analysis["duration"], duration, "one shared duration object");

    assert_eq!(analysis["patterns"][0]["id"], json!(id));
    assert_eq!(analysis["patterns"][0]["chord"], json!("Am"));
    assert_eq!(analysis["patterns"][0]["melody_onsets"], json!(4));
    assert_eq!(
        analysis["patterns"][0]["melody_pitches"],
        json!([30, 32, 34, 36])
    );
    assert_eq!(
        analysis["patterns"][0]["warnings"],
        json!([]),
        "four varied onsets late enough are healthy"
    );

    assert_eq!(analysis["arrangement"].as_array().expect("slots").len(), 2);
    assert_eq!(analysis["arrangement"][0]["slot"], json!(0));
    assert_eq!(analysis["arrangement"][0]["pattern_id"], json!(id));
    assert_eq!(analysis["arrangement"][0]["drum_fill"], json!(true));
    assert_eq!(analysis["arrangement"][1]["drum_fill"], json!(true));
    assert_eq!(
        analysis["loop_seam"],
        json!({
            "from_slot": 1,
            "to_slot": 0,
            "warning": "same chord (Am) across loop seam",
        })
    );

    assert!(server.app.undo.is_empty() && !server.app.dirty);
}
