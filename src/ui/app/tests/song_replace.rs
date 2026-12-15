//! Seam 18: `p` replaces the arrangement cursor slot's pattern reference with the
//! selected pool pattern, while `Shift+P` inserts a new slot there.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, click, press, press_with};
use crate::model::ids::PatternId;
use crate::ui::mouse::{MouseAction, SongPatternCommand};
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;
use crate::ui::test_support::Call;

/// A new song on the Song page with two pool patterns; returns their ids.
fn song_with_two_patterns(app: &mut crate::ui::App) -> (PatternId, PatternId) {
    app.new_song();
    app.new_empty_pattern();
    let first = app.selected_pool().expect("first pool pattern");
    app.new_empty_pattern();
    let second = app.selected_pool().expect("second pool pattern");
    app.tab = Tab::Song;
    (first, second)
}

/// Point the arrangement at `slots` with the given play range.
fn set_arrangement(app: &mut crate::ui::App, slots: Vec<PatternId>, range: (usize, usize)) {
    let song = app.song.as_mut().expect("song");
    song.arrangement = slots;
    song.playback.play_start = range.0;
    song.playback.play_end = range.1;
}

#[test]
fn shift_p_inserts_the_pool_pattern_into_the_arrangement() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().unwrap();
    assert!(app.song.as_ref().unwrap().arrangement.is_empty());
    app.tab = Tab::Song;

    press_with(&mut app, KeyCode::Char('P'), KeyModifiers::SHIFT);
    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![id]);
    assert_eq!(app.song.as_ref().unwrap().playback.play_start, 0);
    assert_eq!(app.song.as_ref().unwrap().playback.play_end, 0);

    press(&mut app, KeyCode::Insert);
    assert_eq!(
        app.song.as_ref().unwrap().arrangement,
        vec![id],
        "Insert is inert on the Song page"
    );

    // An uppercase `P` inserts even when the terminal reports no SHIFT.
    press_with(&mut app, KeyCode::Char('P'), KeyModifiers::NONE);
    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![id, id]);
    assert_eq!(
        app.song.as_ref().unwrap().playback.play_end,
        1,
        "inserting inside the whole range extends its end"
    );
    assert_eq!(app.status_message(), None);
}

#[test]
fn ctrl_and_alt_p_neither_replace_nor_insert() {
    let (_directory, mut app, _log) = app();
    let (first, second) = song_with_two_patterns(&mut app);
    set_arrangement(&mut app, vec![first, second], (0, 1));
    app.pool_selection = Some(second);
    app.arrangement_selection = 0;
    let undo_before = app.undo.len();

    press_with(&mut app, KeyCode::Char('P'), KeyModifiers::CONTROL);
    press_with(&mut app, KeyCode::Char('p'), KeyModifiers::CONTROL);
    press_with(&mut app, KeyCode::Char('P'), KeyModifiers::ALT);
    press_with(&mut app, KeyCode::Char('p'), KeyModifiers::ALT);

    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![first, second]);
    assert_eq!(app.undo.len(), undo_before, "no snapshot pushed");
}

#[test]
fn p_replaces_only_the_cursor_slot_and_leaves_everything_else_alone() {
    let (_directory, mut app, _log) = app();
    let (first, second) = song_with_two_patterns(&mut app);
    set_arrangement(&mut app, vec![first, second, first], (1, 2));
    app.pool_selection = Some(second);
    app.arrangement_selection = 0;
    app.song_focus = SongPane::Pool;
    let patterns_before = app.song.as_ref().unwrap().patterns.clone();

    press(&mut app, KeyCode::Char('p'));

    let song = app.song.as_ref().unwrap();
    assert_eq!(song.arrangement, vec![second, second, first]);
    assert_eq!(song.arrangement.len(), 3, "slot count unchanged");
    assert_eq!(song.playback.play_start, 1, "play range unchanged");
    assert_eq!(song.playback.play_end, 2, "play range unchanged");
    assert_eq!(song.patterns, patterns_before, "definitions untouched");
    for slot in &song.arrangement {
        assert!(
            song.pattern(*slot).is_some(),
            "every slot still resolves its definition"
        );
    }
    assert_eq!(app.arrangement_selection, 0, "cursor unmoved");
    assert_eq!(app.song_focus, SongPane::Pool, "focus unchanged");
    assert_eq!(app.status_message(), None);
}

#[test]
fn p_replaces_the_cursor_slot_whichever_pane_has_focus() {
    let (_directory, mut app, _log) = app();
    let (first, second) = song_with_two_patterns(&mut app);
    set_arrangement(&mut app, vec![first, second], (0, 1));
    app.pool_selection = Some(second);
    app.arrangement_selection = 0;
    app.song_focus = SongPane::Arrangement;

    press(&mut app, KeyCode::Char('p'));

    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![second, second]);
    assert_eq!(app.song_focus, SongPane::Arrangement);
    assert_eq!(app.arrangement_selection, 0);
}

#[test]
fn replacing_a_slot_with_the_pattern_it_already_holds_is_a_noop() {
    let (_directory, mut app, _log) = app();
    let (first, second) = song_with_two_patterns(&mut app);
    set_arrangement(&mut app, vec![first, second], (0, 1));
    app.pool_selection = Some(second);
    app.arrangement_selection = 1;
    let arrangement_before = app.song.as_ref().unwrap().arrangement.clone();
    let undo_before = app.undo.len();
    app.dirty = false;

    press(&mut app, KeyCode::Char('p'));

    assert_eq!(
        app.song.as_ref().unwrap().arrangement,
        arrangement_before,
        "arrangement unchanged"
    );
    assert_eq!(app.undo.len(), undo_before, "no snapshot pushed");
    assert!(!app.is_dirty(), "no dirty flag");
    assert_eq!(app.status_message(), None);
}

#[test]
fn a_real_replace_is_one_undo_step_and_marks_the_song_dirty() {
    let (_directory, mut app, _log) = app();
    let (first, second) = song_with_two_patterns(&mut app);
    set_arrangement(&mut app, vec![first, second, first], (0, 2));
    app.pool_selection = Some(second);
    app.arrangement_selection = 2;
    let undo_before = app.undo.len();
    app.dirty = false;

    press(&mut app, KeyCode::Char('p'));
    assert_eq!(
        app.song.as_ref().unwrap().arrangement,
        vec![first, second, second]
    );
    assert_eq!(app.undo.len(), undo_before + 1, "exactly one snapshot");
    assert!(app.is_dirty(), "a real replace dirties the song");
    assert_eq!(app.status_message(), None);

    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(
        app.song.as_ref().unwrap().arrangement,
        vec![first, second, first],
        "Ctrl+Z restores the previous reference"
    );
}

#[test]
fn p_on_an_empty_arrangement_inserts_at_slot_zero_with_a_zero_range() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().unwrap();
    app.tab = Tab::Song;

    press(&mut app, KeyCode::Char('p'));

    let song = app.song.as_ref().unwrap();
    assert_eq!(song.arrangement, vec![id]);
    assert_eq!(song.playback.play_start, 0);
    assert_eq!(song.playback.play_end, 0);
}

#[test]
fn replace_with_a_cursor_past_the_end_clamps_to_the_last_slot() {
    let (_directory, mut app, _log) = app();
    let (first, second) = song_with_two_patterns(&mut app);
    set_arrangement(&mut app, vec![first, second], (0, 1));
    app.pool_selection = Some(first);
    app.arrangement_selection = 5;

    press(&mut app, KeyCode::Char('p'));

    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![first, first]);
    assert_eq!(
        app.arrangement_selection, 5,
        "the cursor itself never moves"
    );
}

#[test]
fn replacing_and_inserting_while_playing_never_stop_the_transport() {
    let (_directory, mut app, log) = app();
    let (first, second) = song_with_two_patterns(&mut app);
    set_arrangement(&mut app, vec![first, second], (0, 1));
    app.pool_selection = Some(second);
    app.arrangement_selection = 0;
    app.song_focus = SongPane::Pool;
    press(&mut app, KeyCode::Char(' '));
    assert!(app.is_playing(), "song plays");
    log.borrow_mut().clear();

    press(&mut app, KeyCode::Char('p'));
    assert!(app.is_playing(), "replace keeps the transport running");
    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![second, second]);

    press_with(&mut app, KeyCode::Char('P'), KeyModifiers::SHIFT);
    assert!(app.is_playing(), "insert keeps the transport running");
    assert_eq!(app.song.as_ref().unwrap().arrangement.len(), 3);

    assert!(
        !log.borrow().contains(&Call::Stop),
        "no stop recorded: {:?}",
        log.borrow()
    );
    app.stop_transport();
}

#[test]
fn clicking_replace_repoints_the_cursor_slot() {
    let (_directory, mut app, _log) = app();
    let (first, second) = song_with_two_patterns(&mut app);
    set_arrangement(&mut app, vec![first, second, first], (0, 2));
    app.pool_selection = Some(second);
    app.arrangement_selection = 2;
    app.song_focus = SongPane::Arrangement;
    crate::ui::test_support::draw(&mut app, 100, 30);

    let replace_at = (0u16..100)
        .flat_map(|x| (0u16..30).map(move |y| (x, y)))
        .find(|&(x, y)| {
            app.mouse.action_at(x, y) == Some(MouseAction::SongPattern(SongPatternCommand::Replace))
        })
        .expect("the Replace button is rendered on the arrangement action bar");
    click(&mut app, replace_at.0, replace_at.1);

    assert_eq!(
        app.song.as_ref().unwrap().arrangement,
        vec![first, second, second]
    );
}

#[test]
fn the_help_overlay_lists_both_p_and_shift_p_on_the_song_page() {
    let (_directory, mut app, _log) = app();
    app.help_open = true;

    // The Song topic is no longer on the first page: walk every page.
    let mut rows: Vec<String> = Vec::new();
    loop {
        let buffer = crate::ui::test_support::draw(&mut app, 100, 30);
        rows.extend((0u16..30).map(|y| crate::ui::test_support::row_text(&buffer, y)));
        if app.help_page + 1 >= app.help_page_count {
            break;
        }
        press(&mut app, KeyCode::Down);
    }
    let page = rows.join("\n");

    assert!(
        rows.iter()
            .any(|row| row.contains("replace the reference at the arrangement cursor")),
        "Song-page p replace line listed: {page}"
    );
    assert!(
        rows.iter().any(|row| row.contains("Shift+P")
            && row.contains("insert the pool pattern at the arrangement cursor")),
        "Song-page Shift+P insert line listed: {page}"
    );
}
