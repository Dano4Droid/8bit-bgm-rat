//! Cached Song pool/arrangement rows: semantics parity with fresh derivation,
//! warning markers, provenance, layout labels, duplicate/unknown references,
//! use counts, and key handling through the cached rows.

use ratatui::crossterm::event::KeyCode;

use super::derived_analysis_support::draw_song_page;
use super::derived_rows_support::{
    assert_cached_matches_fresh, hand_made_pattern, rows_app, warned_pattern,
};
use super::{click, press};
use crate::model::layout::Layout;
use crate::ui::dialog::Dialog;
use crate::ui::mouse::MouseAction;
use crate::ui::operations::{OperationRequest, execute};
use crate::ui::song::SongPane;
use crate::ui::test_support::{draw, full_song_compiles, reset_full_song_compiles};

#[test]
fn cached_rows_match_fresh_rows_for_every_cell_and_map() {
    let (_directory, mut app) = rows_app();
    let rows = assert_cached_matches_fresh(&app);
    let song = app.song().expect("open song");
    let warned = warned_pattern(&app);
    let hand_made = hand_made_pattern(&app);
    let first = song.patterns[0].id;

    assert_eq!(
        rows.pool_ids,
        song.patterns.iter().map(|p| p.id).collect::<Vec<_>>()
    );
    assert_eq!(rows.pool_rows.len(), 7, "six generated plus hand-made");
    assert_eq!(rows.arrangement_rows.len(), 10, "eight original plus two");
    assert_eq!(rows.pattern_index(first), Some(0));
    assert_eq!(rows.pattern_index(warned), Some(1));
    assert_eq!(rows.pattern_index(999_999), None);
    assert_eq!(rows.pool_selection_index(Some(warned)), Some(1));
    assert_eq!(rows.pool_selection_index(Some(999_999)), Some(0));
    assert_eq!(rows.pool_selection_index(None), Some(0));
    assert_eq!(rows.pool_id(1), Some(warned));
    assert_eq!(rows.pool_id(99), None);

    // Warning markers follow the cached per-pattern diagnostics.
    assert_eq!(rows.pool_rows[1][0], "02!", "warned pattern marker");
    assert_eq!(rows.pool_rows[0][0], "01", "clean pattern has no marker");

    // Provenance cells: generated chord/name, missing progression, hand-made.
    let chord = song.generator.chord;
    let progression = song.libraries.chord(chord).expect("progression");
    assert_eq!(rows.pool_rows[0][4], chord.to_string());
    assert_eq!(rows.pool_rows[0][5], progression.name);
    assert_eq!(rows.pool_rows[2][4], "-");
    assert_eq!(rows.pool_rows[2][5], "-");
    assert_eq!(rows.pool_rows[6][4], "-");
    assert_eq!(rows.pool_rows[6][5], "-");
    assert_eq!(rows.pool_rows[6][6], "-", "hand-made has no spans");
    assert_eq!(rows.pool_rows[1][3], "drums", "explicit layout override");

    // Use counts and duplicate/unknown arrangement references.
    assert_eq!(rows.uses(first), 2);
    assert_eq!(rows.pool_rows[0][2], "2");
    assert_eq!(rows.uses(hand_made), 1);
    assert_eq!(rows.pool_rows[6][2], "1");
    assert_eq!(rows.uses(999_999), 1);
    assert_eq!(rows.slot_pattern_index(0), Some(0));
    assert_eq!(rows.slot_pattern_index(4), Some(0), "duplicate ref decodes");
    assert_eq!(
        rows.slot_pattern_index(8),
        Some(6),
        "hand-made slot decodes"
    );
    assert_eq!(
        rows.slot_pattern_index(9),
        None,
        "unknown ref has no target"
    );
    assert_eq!(rows.arrangement_rows[0][0], "00");
    assert_eq!(rows.arrangement_rows[4][0], "04");
    assert_eq!(rows.arrangement_rows[0][1], rows.arrangement_rows[4][1]);
    assert_eq!(rows.arrangement_rows[0][2], rows.arrangement_rows[4][2]);
    assert_eq!(
        rows.arrangement_rows[0][3], rows.arrangement_rows[4][3],
        "duplicate references share use counts"
    );
    assert_eq!(rows.arrangement_rows[9][0], "09");
    assert_eq!(rows.arrangement_rows[9][1], "01");
    assert_eq!(rows.arrangement_rows[9][2], "MISSING");
    assert_eq!(rows.arrangement_rows[9][3], "1");
    assert_eq!(rows.arrangement_rows[9][4], "-");
    assert_eq!(rows.arrangement_rows[1][4], "drums");

    // The rendered Song page draws the same cached values without compiling.
    reset_full_song_compiles();
    let page = draw_song_page(&mut app, 160, 40);
    assert_eq!(full_song_compiles(), 0, "rows add no compile");
    assert!(page.contains("02!"), "warning marker rendered: {page}");
    assert!(page.contains("MISSING"), "missing slot rendered: {page}");
    assert!(page.contains("drums"), "layout label rendered: {page}");
    let _ = assert_cached_matches_fresh(&app);
}

#[test]
fn pool_row_click_selects_through_the_cached_ids() {
    let (_directory, mut app) = rows_app();
    let _ = draw(&mut app, 140, 40);
    assert_cached_matches_fresh(&app);
    let rows = app.cached_song_rows(app.song().expect("song"));
    let target = rows.pool_id(1).expect("second pool id");

    let (x, y) = find_action(&app, 140, 40, MouseAction::SongPatternRow(1));
    click(&mut app, x, y);
    assert_eq!(app.pool_selection, Some(target));
    assert_eq!(app.song_focus, SongPane::Pool);
}

#[test]
fn delete_prompt_uses_the_cached_use_count_and_refreshes_after_arrangement_edit() {
    let (_directory, mut app) = rows_app();
    let warned = warned_pattern(&app);
    let _ = draw(&mut app, 160, 40);
    let rows = app.cached_song_rows(app.song().expect("song"));
    assert_eq!(rows.uses(warned), 2);

    let (x, y) = find_action(&app, 160, 40, MouseAction::SongPatternRow(1));
    click(&mut app, x, y);
    assert_eq!(app.pool_selection, Some(warned));
    press(&mut app, KeyCode::Delete);
    let Dialog::Confirm { confirm, .. } = app.dialog.as_ref().expect("delete confirm") else {
        panic!("expected a confirm dialog");
    };
    assert!(
        confirm.prompt.contains("used by 2 slot(s)"),
        "prompt counts cached slot references: {}",
        confirm.prompt
    );
    press(&mut app, KeyCode::Esc);

    // A committed arrangement duplication bump refreshes the count map before
    // the next key handling prompt.
    reset_full_song_compiles();
    execute(
        &mut app,
        OperationRequest::DuplicateArrangementSlot { slot: 1 },
    )
    .expect("duplicate slot");
    assert_eq!(full_song_compiles(), 0, "row edit adds no compile");
    let rows = assert_cached_matches_fresh(&app);
    assert_eq!(rows.uses(warned), 3);
    assert_eq!(rows.slot_pattern_index(2), Some(1), "duplicate destination");
    let _ = draw(&mut app, 160, 40);
    press(&mut app, KeyCode::Delete);
    let Dialog::Confirm { confirm, .. } = app.dialog.as_ref().expect("delete confirm") else {
        panic!("expected a confirm dialog");
    };
    assert!(
        confirm.prompt.contains("used by 3 slot(s)"),
        "prompt uses refreshed count map: {}",
        confirm.prompt
    );
}

#[test]
fn cached_rows_keep_existing_layout_override_and_cursor_behavior() {
    let (_directory, mut app) = rows_app();
    let rows = assert_cached_matches_fresh(&app);
    assert_eq!(rows.pool_rows[1][3], "drums");
    assert_eq!(rows.arrangement_rows[1][4], "drums");
    let layout = app.song().expect("song").patterns[1].layout;
    assert_eq!(layout, Some(Layout::DRUMS));
    assert_eq!(app.song_focus, SongPane::Pool);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.song_focus, SongPane::Arrangement);
}

fn find_action(app: &crate::ui::App, width: u16, height: u16, target: MouseAction) -> (u16, u16) {
    for y in 0..height {
        for x in 0..width {
            if app.mouse.action_at(x, y) == Some(target) {
                return (x, y);
            }
        }
    }
    panic!("no {target:?} target in the rendered frame");
}
