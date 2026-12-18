//! Tracker header visibility for chord spans: the first span's root plus the
//! capped extra locations, visible without opening Pattern Info.

use super::tracker_spans::{A, rendered, set_spans};
use super::{app, open_tracker};

#[test]
fn the_header_lists_extra_span_locations_capped_at_three() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    // (span locations, expected header text, forbidden header text)
    let cases: &[(&[u8], &str, &[&str])] = &[
        (&[], "chord -  layout", &["+["]),
        (&[0], "chord C  layout", &["+["]),
        (&[0, 8], "chord C +[8]", &["…"]),
        (&[0, 4, 8], "chord C +[4,8]", &["…"]),
        (&[0, 4, 8, 12], "chord C +[4,8,12]", &["…"]),
        (&[0, 4, 8, 12, 15], "chord C +[4,8,12,…]", &[]),
    ];
    for (locs, expected, forbidden) in cases {
        let spec: Vec<(u8, &str, Option<u8>)> = locs.iter().map(|&loc| (loc, A, None)).collect();
        set_spans(&mut app, id, &spec);
        let text = rendered(&mut app);
        let header = text
            .lines()
            .find(|row| row.contains("chord "))
            .unwrap_or_else(|| panic!("tracker header in:\n{text}"));
        assert!(
            header.contains(expected),
            "{expected:?} not in header {header:?}:\n{text}"
        );
        for gone in *forbidden {
            assert!(
                !header.contains(gone),
                "{gone:?} must not appear in header {header:?}"
            );
        }
    }
}

#[test]
fn the_header_shows_the_shared_symbol_for_non_c_and_seventh_qualities() {
    let (_directory, mut app, _log) = app();
    let id = open_tracker(&mut app);
    // A minor: root at cell 9 with tones forming [0, 3, 7].
    let a_minor = "109039090209";
    set_spans(&mut app, id, &[(0, a_minor, None)]);
    let header = rendered(&mut app)
        .lines()
        .find(|row| row.contains("chord "))
        .expect("tracker header")
        .to_owned();
    assert!(
        header.contains("chord Am  layout"),
        "non-C root symbol in header: {header}"
    );

    // Dm7: two `1` cells (C and F), a `2` root (D), and a `3` fifth (A).
    let dm7 = "102001000309";
    set_spans(&mut app, id, &[(0, dm7, None)]);
    let header = rendered(&mut app)
        .lines()
        .find(|row| row.contains("chord "))
        .expect("tracker header")
        .to_owned();
    assert!(header.contains("chord Dm7  layout"), "seventh: {header}");
}
