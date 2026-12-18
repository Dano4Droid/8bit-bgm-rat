//! Pattern provenance entries: generated bar entries, repeat-bar entries, and
//! legacy or unknown entry lines in the info popup.

use super::song_info_support::{edit_song, line_after_progression, popup_text, set_origin_entries};
use super::{app, generated};

#[test]
fn generate_song_records_the_creating_bars_entries_on_each_new_pattern() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);

    let song = app.song.as_ref().expect("song");
    let ids: Vec<u64> = song
        .patterns
        .iter()
        .map(|pattern| u64::from(pattern.id))
        .collect();
    assert_eq!(ids, vec![0, 1, 2, 3, 4, 5], "six pool patterns");
    assert_eq!(
        song.arrangement,
        vec![0, 1, 2, 3, 0, 1, 4, 5],
        "pattern ids per bar 0..7"
    );
    let stored: Vec<Vec<usize>> = song
        .patterns
        .iter()
        .map(|pattern| {
            pattern
                .origin
                .as_ref()
                .expect("generated origin")
                .entries
                .clone()
        })
        .collect();
    assert_eq!(
        stored,
        vec![vec![0], vec![1], vec![2], vec![3], vec![6], vec![7, 8]],
        "stored entries of the patterns created by bars 0, 1, 2, 3, 6 and 7"
    );

    for (id, expected) in [
        (0, "entry 1"),
        (1, "entry 2"),
        (2, "entry 3"),
        (3, "entry 4"),
        (4, "entry 7"),
        (5, "entries 8, 9"),
    ] {
        app.pool_selection = Some(id);
        let text = popup_text(&mut app);
        let entry_line = line_after_progression(&text);
        assert!(entry_line.contains(expected), "pattern {id}: {entry_line}");
        assert!(
            !text.contains("entry unknown"),
            "a fresh song never reports all-unknown: {text}"
        );
    }
}

#[test]
fn repeat_bars_keep_only_the_creating_bars_entries() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);

    let song = app.song.as_ref().expect("song");
    assert_eq!(
        song.arrangement[4], song.arrangement[0],
        "bar 4 repeats bar 0"
    );
    assert_eq!(
        song.arrangement[5], song.arrangement[1],
        "bar 5 repeats bar 1"
    );
    assert_eq!(
        song.patterns[0]
            .origin
            .as_ref()
            .expect("generated origin")
            .entries,
        vec![0],
        "bar 0's pattern keeps only bar 0's entries, never a union with bar 4's"
    );
    assert_eq!(
        song.patterns[1]
            .origin
            .as_ref()
            .expect("generated origin")
            .entries,
        vec![1],
        "bar 1's pattern keeps only bar 1's entries, never a union with bar 5's"
    );
}

#[test]
fn the_popup_shows_entry_unknown_for_a_legacy_pattern_with_no_stored_entries() {
    let (directory, mut app, _log) = app();
    generated(&mut app);
    // Whole-song generation records entries now; clear every pattern's list
    // so the saved file is exactly the legacy shape with none stored.
    edit_song(&mut app, |song| {
        for pattern in &mut song.patterns {
            pattern.origin.as_mut().expect("generated origin").entries = Vec::new();
        }
    });
    assert!(app.save_to("LegacySong", None));

    // An empty list is omitted on disk, so the reloaded file is exactly the
    // legacy shape with no stored entries at all.
    let path = crate::storage::song_path(directory.path(), "LegacySong");
    let bytes = std::fs::read(path).expect("the song file saves");
    let decoded = crate::storage::decode_for_tests(&bytes);
    let saved = String::from_utf8(decoded).expect("the saved JSON is UTF-8");
    let value: serde_json::Value = serde_json::from_str(&saved).expect("the song parses");
    for pattern in value["patterns"].as_array().expect("patterns") {
        assert!(
            pattern["origin"].get("entries").is_none(),
            "an empty entries list is omitted: {pattern}"
        );
    }

    app.open_song_name("LegacySong");
    let text = popup_text(&mut app);
    let entry_line = line_after_progression(&text);
    assert!(
        entry_line.contains("entry unknown"),
        "legacy entries stay unknown: {entry_line}"
    );
    assert!(!text.contains("inferred"), "never inferred: {text}");
}

#[test]
fn the_popup_shows_entry_unknown_when_the_progression_is_missing_or_an_index_is_out_of_range() {
    let (_directory, mut app, _log) = app();
    generated(&mut app);
    set_origin_entries(&mut app, vec![0]);

    // The origin progression can no longer be resolved.
    edit_song(&mut app, |song| {
        song.patterns[0]
            .origin
            .as_mut()
            .expect("generated origin")
            .params
            .chord = 999;
    });
    let text = popup_text(&mut app);
    assert!(text.contains("progression -"), "{text}");
    assert!(!text.contains("progression 999"), "{text}");
    assert!(
        line_after_progression(&text).contains("entry unknown"),
        "missing progression: {text}"
    );

    // Any single out-of-range index makes the whole line unknown.
    let chord = app.song().expect("song").patterns[0]
        .origin
        .as_ref()
        .expect("generated origin")
        .params
        .chord;
    assert_eq!(chord, 999, "the progression is still the missing one");
    let real_chord = app.song().expect("song").generator.chord;
    edit_song(&mut app, |song| {
        song.patterns[0]
            .origin
            .as_mut()
            .expect("generated origin")
            .params
            .chord = real_chord;
    });
    set_origin_entries(&mut app, vec![0, 999]);
    let text = popup_text(&mut app);
    let entry_line = line_after_progression(&text);
    assert!(
        entry_line.contains("entry unknown"),
        "one out-of-range index: {entry_line}"
    );
    assert!(!text.contains("inferred"), "never inferred: {text}");
}
