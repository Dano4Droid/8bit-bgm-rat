//! Committed pattern, arrangement, generator, library, metadata, play-range,
//! and looping edits bump the revision and refresh the cached Song rows.

use super::derived_analysis_support::draw_song_page;
use super::derived_rows_support::{
    assert_bump_rows_refreshes, assert_cached_matches_fresh, assert_rows_refreshed, dashed_pattern,
    hand_made_pattern, rows_app, warned_pattern,
};
use crate::model::layout::Layout;
use crate::ui::operations::{
    GeneratorUpdateFields, LibraryKind as OpLibraryKind, OperationRequest, execute,
};

#[test]
fn pattern_and_arrangement_edits_refresh_pool_and_arrangement_rows() {
    let (_directory, mut app) = rows_app();
    let warned = warned_pattern(&app);
    let dashed = dashed_pattern(&app);
    let hand_made = hand_made_pattern(&app);
    let first = app.song().expect("song").patterns[0].id;
    let _ = assert_rows_refreshed(&mut app);

    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::RenamePattern {
                pattern_id: warned,
                name: "Lead".to_owned(),
            },
        )
        .expect("rename pattern");
    });
    assert_eq!(rows.pool_rows[1][1], "Lead");
    assert_eq!(rows.arrangement_rows[1][2], "Lead");
    let page = draw_song_page(&mut app, 140, 40);
    assert!(page.contains("Lead"), "renamed row rendered: {page}");

    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::SetChordSpan {
                pattern_id: hand_made,
                loc: 0,
                notes: crate::model::chord::ChordMask::parse("209019030909").expect("C mask"),
                base: None,
            },
        )
        .expect("chord span");
    });
    assert_eq!(rows.pool_rows[6][6], "1", "span count refreshed");

    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::SetPatternLayout {
                pattern_id: dashed,
                layout: Some(Layout::REVERB),
            },
        )
        .expect("layout edit");
    });
    assert_eq!(rows.pool_rows[2][3], "reverb", "layout label refreshed");

    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(app, OperationRequest::DuplicateArrangementSlot { slot: 0 })
            .expect("duplicate slot");
    });
    assert_eq!(rows.arrangement_rows.len(), 11);
    assert_eq!(rows.uses(first), 3, "use count map refreshed");

    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::InsertArrangementReference {
                pattern_id: hand_made,
                slot: 0,
            },
        )
        .expect("insert slot");
    });
    assert_eq!(rows.arrangement_rows.len(), 12);
    assert_eq!(rows.arrangement_rows[0][1], "07");
    assert_eq!(rows.uses(hand_made), 2);
    assert_eq!(rows.slot_pattern_index(0), Some(6));

    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::ReplaceArrangementReference {
                pattern_id: warned,
                slot: 0,
            },
        )
        .expect("replace slot");
    });
    assert_eq!(rows.arrangement_rows[0][1], "02");
    assert_eq!(rows.arrangement_rows[0][2], "Lead");
    assert_eq!(rows.uses(warned), 3);
    assert_eq!(rows.uses(hand_made), 1);

    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::MoveArrangementSlot { slot: 2, to: 0 },
        )
        .expect("move slot");
    });
    assert_eq!(rows.slot_pattern_index(0), Some(0), "slot order refreshed");
    assert_eq!(rows.slot_pattern_index(2), Some(1));

    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(app, OperationRequest::RemoveArrangementSlot { slot: 0 }).expect("remove slot");
    });
    assert_eq!(rows.arrangement_rows.len(), 11);
    assert_eq!(rows.uses(warned), 3);
    assert_eq!(rows.slot_pattern_index(0), Some(0));
    assert_eq!(rows.slot_pattern_index(1), Some(1));
}

#[test]
fn generator_library_metadata_range_and_loop_edits_refresh_rows() {
    let (_directory, mut app) = rows_app();
    let hand_made = hand_made_pattern(&app);
    let _ = assert_rows_refreshed(&mut app);

    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::UpdateGenerator {
                fields: GeneratorUpdateFields {
                    layout: Some(Layout::REVERB),
                    ..GeneratorUpdateFields::default()
                },
            },
        )
        .expect("generator layout edit");
    });
    let handmade_index = app
        .song()
        .expect("song")
        .patterns
        .iter()
        .position(|pattern| pattern.id == hand_made)
        .expect("hand-made index");
    assert_eq!(
        rows.pool_rows[handmade_index][3], "reverb",
        "inherited layout refreshed from generator edit"
    );
    assert_eq!(rows.pool_rows[1][3], "drums", "explicit override kept");

    let tone_id = app.song().expect("song").libraries.tones[0].id;
    let before_library = assert_cached_matches_fresh(&app);
    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::RenameLibraryItem {
                kind: OpLibraryKind::Tones,
                id: tone_id,
                name: "Renamed tone".to_owned(),
            },
        )
        .expect("library rename");
    });
    assert_eq!(
        rows, before_library,
        "library edit refreshes identical rows"
    );

    let before = assert_cached_matches_fresh(&app);
    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::SetSongMetadata {
                title: Some("Title".to_owned()),
                author: None,
                notes: None,
            },
        )
        .expect("metadata edit");
    });
    assert_eq!(
        rows, before,
        "metadata change refreshes with identical rows"
    );

    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(
            app,
            OperationRequest::SetPlayRange {
                play_start: None,
                play_end: Some(1),
            },
        )
        .expect("range edit");
    });
    assert_eq!(rows, before, "play-range change refreshes identical rows");

    let rows = assert_bump_rows_refreshes(&mut app, |app| {
        execute(app, OperationRequest::SetSongLooping { looping: false }).expect("looping edit");
    });
    assert_eq!(rows, before, "looping change refreshes identical rows");
}
