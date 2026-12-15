//! The Song-page `F2` pattern rename dialog, driven through the shell seam.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, generated, press, press_with, retype};
use crate::model::ids::PatternId;
use crate::ui::dialog::Dialog;
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;
use crate::ui::test_support::Call;

fn pattern_name(app: &crate::ui::App, id: PatternId) -> String {
    app.song.as_ref().unwrap().pattern(id).unwrap().name.clone()
}

/// A new song with one pool pattern on the Song page; returns its id.
fn song_with_pattern(app: &mut crate::ui::App) -> PatternId {
    app.new_song();
    app.new_empty_pattern();
    app.tab = Tab::Song;
    app.selected_pool().expect("a pool pattern")
}

fn clear_field(app: &mut crate::ui::App) {
    press(app, KeyCode::Home);
    for _ in 0..80 {
        press(app, KeyCode::Delete);
    }
}

fn dialog_error(app: &crate::ui::App) -> Option<String> {
    match app.dialog.as_ref() {
        Some(Dialog::Text { error, .. }) => error.clone(),
        _ => None,
    }
}

#[test]
fn f2_opens_a_prefilled_rename_prompt_and_enter_commits_the_trimmed_name() {
    let (_directory, mut app, _log) = app();
    let id = song_with_pattern(&mut app);
    let original = pattern_name(&app, id);
    app.dirty = false;

    press(&mut app, KeyCode::F(2));
    match app.dialog.as_ref().expect("rename dialog opens") {
        Dialog::Text { title, field, .. } => {
            assert_eq!(title, "Rename pattern");
            assert_eq!(field.value(), original);
            assert_eq!(field.cursor(), original.chars().count(), "caret at the end");
        }
        other => panic!("expected a text dialog, got {other:?}"),
    }

    retype(&mut app, "  Bass* Lead_2  ");
    assert!(app.dialog.is_none(), "dialog closes on commit");
    assert_eq!(pattern_name(&app, id), "Bass* Lead_2", "value is trimmed");
    assert!(app.is_dirty(), "a real rename marks the song dirty");
    assert_eq!(app.status_message(), Some("Renamed"));
}

#[test]
fn confirming_the_unchanged_name_is_a_noop() {
    let (_directory, mut app, _log) = app();
    let id = song_with_pattern(&mut app);
    let original = pattern_name(&app, id);
    app.dirty = false;
    let undo_before = app.undo.len();

    press(&mut app, KeyCode::F(2));
    press(&mut app, KeyCode::Enter);

    assert!(app.dialog.is_none(), "dialog closes");
    assert_eq!(pattern_name(&app, id), original);
    assert_eq!(app.undo.len(), undo_before, "no undo snapshot");
    assert!(!app.is_dirty(), "no dirty flag");
}

#[test]
fn esc_cancels_the_rename_without_changes() {
    let (_directory, mut app, _log) = app();
    let id = song_with_pattern(&mut app);
    let original = pattern_name(&app, id);
    app.dirty = false;
    let undo_before = app.undo.len();

    press(&mut app, KeyCode::F(2));
    clear_field(&mut app);
    for c in "Junk".chars() {
        press(&mut app, KeyCode::Char(c));
    }
    press(&mut app, KeyCode::Esc);

    assert!(app.dialog.is_none(), "dialog closes");
    assert_eq!(pattern_name(&app, id), original);
    assert_eq!(app.undo.len(), undo_before);
    assert!(!app.is_dirty());
}

#[test]
fn an_empty_name_is_refused_inline_and_typing_clears_the_error() {
    let (_directory, mut app, _log) = app();
    let id = song_with_pattern(&mut app);
    let original = pattern_name(&app, id);

    press(&mut app, KeyCode::F(2));
    clear_field(&mut app);
    press(&mut app, KeyCode::Char(' '));
    press(&mut app, KeyCode::Enter);

    assert!(app.dialog.is_some(), "dialog stays open");
    assert_eq!(dialog_error(&app).as_deref(), Some("enter a name"));
    assert_eq!(pattern_name(&app, id), original);

    press(&mut app, KeyCode::Char('x'));
    assert_eq!(
        dialog_error(&app),
        None,
        "typing a valid name clears the error"
    );

    press(&mut app, KeyCode::Enter);
    assert!(
        app.dialog.is_none(),
        "dialog closes on the corrected commit"
    );
    assert_eq!(pattern_name(&app, id), "x");
}

#[test]
fn a_rename_is_one_undo_step_and_redo_reapplies_it() {
    let (_directory, mut app, _log) = app();
    let id = song_with_pattern(&mut app);
    let original = pattern_name(&app, id);
    let undo_before = app.undo.len();

    press(&mut app, KeyCode::F(2));
    retype(&mut app, "Lead");
    assert_eq!(app.undo.len(), undo_before + 1, "exactly one snapshot");

    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(
        pattern_name(&app, id),
        original,
        "undo restores the old name"
    );

    press_with(&mut app, KeyCode::Char('y'), KeyModifiers::CONTROL);
    assert_eq!(pattern_name(&app, id), "Lead", "redo reapplies the rename");
}

#[test]
fn a_rename_updates_pool_and_arrangement_rows_without_touching_slots_or_range() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let first = app.selected_pool().unwrap();
    app.new_empty_pattern();
    let second = app.selected_pool().unwrap();
    app.pool_selection = Some(first);
    app.tab = Tab::Song;
    {
        let song = app.song.as_mut().unwrap();
        song.arrangement = vec![first, second, first];
        song.playback.play_start = 1;
        song.playback.play_end = 2;
    }
    let arrangement_before = app.song.as_ref().unwrap().arrangement.clone();

    press(&mut app, KeyCode::F(2));
    retype(&mut app, "Qqq* Lead");

    let song = app.song.as_ref().unwrap();
    assert_eq!(song.pattern(first).unwrap().name, "Qqq* Lead");
    assert_eq!(
        song.arrangement, arrangement_before,
        "slot ids and order unchanged"
    );
    assert_eq!(song.playback.play_start, 1);
    assert_eq!(song.playback.play_end, 2, "play range unchanged");

    let (pool, _ids) = crate::ui::song::pool_rows(song);
    assert!(
        pool.iter().any(|row| row[1] == "Qqq* Lead"),
        "pool row shows it"
    );

    let buffer = crate::ui::test_support::draw(&mut app, 100, 30);
    let page: String = (0u16..30)
        .map(|y| crate::ui::test_support::row_text(&buffer, y))
        .collect();
    assert_eq!(
        page.matches("Qqq* Lead").count(),
        2,
        "both referencing slots show the full name; the 8-wide pool name \
         column clips the pool row at this size: {page}"
    );
    assert_eq!(
        page.matches("Qqq* Lea").count(),
        3,
        "pool row plus both referencing slots: {page}"
    );
}

#[test]
fn f2_targets_the_pool_selection_whichever_pane_has_focus() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let first = app.selected_pool().unwrap();
    let first_name = pattern_name(&app, first);
    app.new_empty_pattern();
    let second = app.selected_pool().unwrap();
    let second_name = pattern_name(&app, second);
    app.pool_selection = Some(first);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Arrangement;

    press(&mut app, KeyCode::F(2));
    match app.dialog.as_ref().expect("rename dialog opens") {
        Dialog::Text { field, .. } => assert_eq!(field.value(), first_name),
        other => panic!("expected a text dialog, got {other:?}"),
    }
    retype(&mut app, "Targeted");

    assert_eq!(pattern_name(&app, first), "Targeted");
    assert_eq!(
        pattern_name(&app, second),
        second_name,
        "other pattern untouched"
    );
}

#[test]
fn f2_with_an_empty_pool_opens_no_dialog() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.tab = Tab::Song;

    press(&mut app, KeyCode::F(2));

    assert!(app.dialog.is_none());
}

#[test]
fn renaming_while_playing_keeps_the_transport_running() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    app.tab = Tab::Song;
    let id = app.selected_pool().expect("a pool pattern");

    press(&mut app, KeyCode::Char(' '));
    assert!(app.is_playing(), "song plays");
    log.borrow_mut().clear();

    press(&mut app, KeyCode::F(2));
    assert!(app.dialog.is_some(), "dialog opens during playback");
    assert!(
        app.is_playing(),
        "opening the dialog does not stop playback"
    );
    retype(&mut app, "Playing Lead");

    assert_eq!(pattern_name(&app, id), "Playing Lead");
    assert!(app.is_playing(), "transport still running after the rename");
    assert_eq!(app.playing, crate::ui::playback::PlaybackKind::Song);
    assert!(
        !log.borrow().contains(&Call::Stop),
        "no Stop recorded: {:?}",
        log.borrow()
    );
    app.stop_transport();
}

#[test]
fn the_help_overlay_lists_the_song_page_f2_binding_and_keeps_the_lists_line() {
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
        page.contains("rename the selected pool pattern"),
        "Song-page F2 line listed: {page}"
    );
    assert!(
        rows.iter().any(|row| row.contains("F2")
            && row.contains("rename")
            && !row.contains("selected pool")),
        "Lists-group F2 rename line stays: {page}"
    );
}
