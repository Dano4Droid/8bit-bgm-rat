//! `get_library` chord-entry symbols over the wire: the shared Rust
//! decoder with explicit base/derived root, repeat-chain resolution,
//! malformed-entry nulls, and round-trip/library-file isolation.

use serde_json::{Value, json};

use super::library_generator::{ok_result, post};
use super::started_app;
use crate::model::chord::{Chord, ChordEntry, ChordMask};

fn mask(text: &str) -> ChordMask {
    ChordMask::parse(text).expect("literal mask parses")
}

fn chord(id: u32, entries: Vec<ChordEntry>) -> Chord {
    Chord {
        id,
        name: format!("Chord {id}"),
        bars: 16,
        entries,
    }
}

fn notes(loc: u16, text: &str, base: Option<u8>) -> ChordEntry {
    ChordEntry::notes(loc, mask(text), base)
}

fn symbol_at(chords: &[Value], chord_index: usize, entry_index: usize) -> Value {
    chords[chord_index]["entries"][entry_index]["symbol"].clone()
}

#[test]
fn chord_entry_symbols_decode_masks_repeats_and_malformed_entries() {
    let mut server = started_app();
    {
        let library = &mut server.app.song.as_mut().expect("song").libraries;
        library.chords = vec![
            chord(
                24,
                vec![
                    notes(0, "209019030909", None),
                    notes(16, "109039090209", None),
                    notes(32, "102001000309", None),
                    notes(48, "209019030909", Some(9)),
                    notes(64, "200000020000", None),
                    notes(80, "030000200010", None),
                    notes(96, "000200100030", None),
                    notes(112, "201000000009", None),
                ],
            ),
            chord(
                25,
                vec![
                    notes(0, "109039090209", None),
                    ChordEntry::repeat(16, 0),
                    ChordEntry::repeat(32, 1),
                    notes(48, "209019030909", Some(9)),
                    ChordEntry::repeat(64, 3),
                    ChordEntry::repeat(80, 4),
                ],
            ),
            chord(
                26,
                vec![
                    ChordEntry::repeat(0, 99),
                    ChordEntry {
                        loc: 16,
                        notes: None,
                        repeat: None,
                        base: None,
                    },
                    ChordEntry::repeat(32, 6),
                    ChordEntry::repeat(48, 48),
                ],
            ),
            chord(
                27,
                vec![ChordEntry::repeat(0, 1), ChordEntry::repeat(16, 0)],
            ),
        ];
    }
    let library_before = serde_json::to_value(&server.app.song.as_ref().expect("song").libraries)
        .expect("library json");
    assert!(
        library_before["chords"][0]["entries"][0]
            .get("symbol")
            .is_none()
    );

    let result = ok_result(&post(&mut server, "get_library", json!({})));
    let chords = result["library"]["chords"]
        .as_array()
        .expect("chords array");

    // Mask entries: derived root, explicit base, multi-root, sharp
    // accidentals, and an unmatched interval set with empty quality.
    for (index, expected) in [
        (0, "C"),
        (1, "Am"),
        (2, "Dm7"),
        (3, "A"),
        (4, "G"),
        (5, "F#"),
        (6, "D#m"),
        (7, "C"),
    ] {
        assert_eq!(
            symbol_at(chords, 0, index),
            json!(expected),
            "mask entry {index}"
        );
    }

    // Repeat entries resolve one-level and chained repeats, including
    // a target whose explicit base overrides the mask root.
    for (index, expected) in [(1, "Am"), (2, "Am"), (3, "A"), (4, "A"), (5, "A")] {
        assert_eq!(
            symbol_at(chords, 1, index),
            json!(expected),
            "repeat entry {index}"
        );
    }

    // Malformed entries are the only nulls: out-of-range target,
    // neither notes nor repeat, a chain to that entry, and self/cyclic
    // chains bounded by the entry count.
    for index in 0..4 {
        assert_eq!(
            symbol_at(chords, 2, index),
            Value::Null,
            "malformed {index}"
        );
    }
    for index in 0..2 {
        assert_eq!(symbol_at(chords, 3, index), Value::Null, "cycle {index}");
    }

    // Other families, other chord fields, and file serialization keep
    // their original shape: symbol exists only in the API result.
    for family in [
        "presets",
        "bass",
        "drums",
        "rhythms",
        "tones",
        "instruments",
    ] {
        assert_eq!(
            result["library"][family], library_before[family],
            "{family} unchanged"
        );
    }
    for (chord_index, source) in server
        .app
        .song
        .as_ref()
        .expect("song")
        .libraries
        .chords
        .iter()
        .enumerate()
    {
        assert_eq!(chords[chord_index]["id"], json!(source.id));
        assert_eq!(chords[chord_index]["name"], json!(source.name));
        assert_eq!(chords[chord_index]["bars"], json!(source.bars));
        assert_eq!(
            chords[chord_index]["entries"]
                .as_array()
                .expect("entries")
                .len(),
            source.entries.len()
        );
    }
    let library_after = serde_json::to_value(&server.app.song.as_ref().expect("song").libraries)
        .expect("library json");
    assert_eq!(library_after, library_before, "model unchanged");
    let song_json =
        serde_json::to_string(server.app.song.as_ref().expect("song")).expect("song json");
    assert!(!song_json.contains("\"symbol\""), "{song_json}");
    assert!(server.app.undo.is_empty() && !server.app.dirty);
}
