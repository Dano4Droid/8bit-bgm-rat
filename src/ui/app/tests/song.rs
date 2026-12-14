//! Seam 18: song transport/defaults and the Song page's pool/arrangement operations.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, click, press, press_with};
use crate::generator::generate_song;
use crate::model::ids::PatternId;
use crate::model::note::LaneNote;
use crate::model::song::PATTERN_STEPS;
use crate::model::step::Lane;
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;

fn generated_song(
    app: &mut crate::ui::App,
) -> (Vec<crate::model::song::Pattern>, Vec<PatternId>, u16) {
    let song = app.song.as_ref().expect("song");
    let generated = generate_song(&song.generator, &song.libraries).expect("generate");
    (
        generated.patterns,
        generated.arrangement,
        generated.timing.speed,
    )
}

#[test]
fn an_empty_song_page_renders_its_two_panes() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.tab = Tab::Song;
    let buffer = crate::ui::test_support::draw(&mut app, 100, 30);
    let page: String = (0u16..30)
        .map(|y| crate::ui::test_support::row_text(&buffer, y))
        .collect();
    assert!(page.contains("Pattern pool"), "{page}");
    assert!(page.contains("Arrangement"), "{page}");
    assert!(page.contains("pattern pool  0 patterns"), "{page}");
}

#[test]
fn a_new_song_has_preset_zero_and_an_empty_range() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let song = app.song.as_ref().unwrap();
    assert_eq!(song.generator.preset, Some(0));
    assert_eq!(song.generator.speed, 216);
    assert_eq!(song.generator.chord, 0);
    assert_eq!(song.generator.bass, 4);
    assert_eq!(song.generator.bass_quantize, 14);
    assert_eq!(song.generator.drums, 4);
    assert_eq!(song.generator.melo_tone, 11);
    assert_eq!(song.generator.sub_tone, 11);
    assert_eq!(song.generator.melo_lowest_note, 28);
    assert_eq!(song.generator.melo_density, 2);
    assert_eq!(song.generator.bars, 8);
    assert_eq!(song.playback.play_start, 0);
    assert_eq!(song.playback.play_end, 0);
    assert_eq!(song.arrangement.len(), 0);
}

#[test]
fn generate_song_sets_the_whole_range_and_ctrl_shift_backspace_resets_it() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let (patterns, arrangement, speed) = generated_song(&mut app);
    let len = arrangement.len();
    app.apply_generated_song(patterns, arrangement, speed);
    {
        let song = app.song.as_ref().unwrap();
        assert_eq!(song.playback.play_start, 0);
        assert_eq!(song.playback.play_end, len - 1);
        assert_eq!(song.generator.speed, speed);
    }

    app.tab = Tab::Song;
    app.arrangement_selection = 3;
    press_with(&mut app, KeyCode::Left, KeyModifiers::CONTROL);
    assert_eq!(app.song.as_ref().unwrap().playback.play_start, 3);
    press_with(&mut app, KeyCode::Right, KeyModifiers::CONTROL);
    assert_eq!(app.song.as_ref().unwrap().playback.play_end, 3);

    press_with(
        &mut app,
        KeyCode::Backspace,
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    let song = app.song.as_ref().unwrap();
    assert_eq!(song.playback.play_start, 0);
    assert_eq!(song.playback.play_end, len - 1);
}

#[test]
fn plain_home_and_end_move_the_selection_without_changing_the_range() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let (patterns, arrangement, speed) = generated_song(&mut app);
    let len = arrangement.len();
    app.apply_generated_song(patterns, arrangement, speed);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = 2;
    {
        let song = app.song.as_mut().unwrap();
        song.playback.play_start = 1;
        song.playback.play_end = len - 2;
    }
    press(&mut app, KeyCode::End);
    assert_eq!(app.arrangement_selection, len - 1);
    press(&mut app, KeyCode::Home);
    assert_eq!(app.arrangement_selection, 0);
    let song = app.song.as_ref().unwrap();
    assert_eq!(song.playback.play_start, 1);
    assert_eq!(song.playback.play_end, len - 2);
}

#[test]
fn removing_slots_clamps_both_handles_and_the_empty_arrangement_stores_zero() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let (patterns, arrangement, speed) = generated_song(&mut app);
    let len = arrangement.len();
    app.apply_generated_song(patterns, arrangement, speed);
    {
        let song = app.song.as_mut().unwrap();
        song.playback.play_start = len - 1;
        song.playback.play_end = len - 1;
    }
    app.song_focus = SongPane::Arrangement;
    for _ in 0..len {
        app.remove_arrangement_slot();
        let song = app.song.as_ref().unwrap();
        if let Some(last) = song.arrangement.len().checked_sub(1) {
            assert!(song.playback.play_start <= song.playback.play_end);
            assert!(song.playback.play_end <= last);
        }
    }
    let song = app.song.as_ref().unwrap();
    assert_eq!(song.arrangement.len(), 0);
    assert_eq!(song.playback.play_start, 0);
    assert_eq!(song.playback.play_end, 0);
}

#[test]
fn a_collapsed_tie_drags_left_back_to_start_and_right_back_to_end() {
    fn collapsed_song() -> (
        tempfile::TempDir,
        crate::ui::App,
        std::rc::Rc<std::cell::RefCell<Vec<crate::ui::test_support::Call>>>,
    ) {
        let (directory, mut app, log) = app();
        app.new_song();
        let (patterns, arrangement, speed) = generated_song(&mut app);
        let len = arrangement.len();
        app.apply_generated_song(patterns, arrangement, speed);
        let song = app.song.as_mut().unwrap();
        song.playback.play_start = len - 1;
        song.playback.play_end = len - 1;
        app.tab = Tab::Song;
        let buffer = crate::ui::test_support::draw(&mut app, 100, 30);
        let (rect, _) = app.range_strip.expect("range strip");
        // The collapsed handles share one cell, drawn as `E`.
        strip_handle_x(&buffer, rect, 'E').expect("tie cell");
        (directory, app, log)
    }

    // Drag the tie cell left: S moves off the end, E stays.
    {
        let (_directory, mut app, _log) = collapsed_song();
        let (rect, len) = app.range_strip.unwrap();
        let end_x = strip_handle_x(&crate::ui::test_support::draw(&mut app, 100, 30), rect, 'E')
            .expect("tie cell");
        app.handle_mouse(tie_click(end_x, rect.y));
        app.handle_mouse(tie_drag(end_x - 1, rect.y));
        let song = app.song.as_ref().unwrap();
        assert!(
            song.playback.play_start < len - 1,
            "S moved left off the tie: {}",
            song.playback.play_start
        );
        assert_eq!(song.playback.play_end, len - 1);
        app.handle_mouse(tie_up());
    }

    // Drag the tie cell right: both clamp, so the range stays collapsed.
    {
        let (_directory, mut app, _log) = collapsed_song();
        let (rect, len) = app.range_strip.unwrap();
        let end_x = strip_handle_x(&crate::ui::test_support::draw(&mut app, 100, 30), rect, 'E')
            .expect("tie cell");
        app.handle_mouse(tie_click(end_x, rect.y));
        app.handle_mouse(tie_drag(end_x + 1, rect.y));
        let song = app.song.as_ref().unwrap();
        assert_eq!(song.playback.play_start, len - 1, "S clamps against E");
        assert_eq!(song.playback.play_end, len - 1, "E stayed on the tie");
        app.handle_mouse(tie_up());
    }
}

fn strip_handle_x(
    buffer: &ratatui::buffer::Buffer,
    rect: ratatui::layout::Rect,
    handle: char,
) -> Option<u16> {
    let row = crate::ui::test_support::row_text(buffer, rect.y);
    row.chars()
        .skip(usize::from(rect.x))
        .take(usize::from(rect.width))
        .position(|cell| cell == handle)
        .map(|offset| rect.x + offset as u16)
}

fn tie_click(column: u16, row: u16) -> ratatui::crossterm::event::MouseEvent {
    use ratatui::crossterm::event::{MouseButton, MouseEventKind};
    ratatui::crossterm::event::MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: ratatui::crossterm::event::KeyModifiers::NONE,
    }
}

fn tie_drag(column: u16, row: u16) -> ratatui::crossterm::event::MouseEvent {
    use ratatui::crossterm::event::{MouseButton, MouseEventKind};
    ratatui::crossterm::event::MouseEvent {
        kind: MouseEventKind::Drag(MouseButton::Left),
        column,
        row,
        modifiers: ratatui::crossterm::event::KeyModifiers::NONE,
    }
}

fn tie_up() -> ratatui::crossterm::event::MouseEvent {
    use ratatui::crossterm::event::{MouseButton, MouseEventKind};
    ratatui::crossterm::event::MouseEvent {
        kind: MouseEventKind::Up(MouseButton::Left),
        column: 0,
        row: 0,
        modifiers: ratatui::crossterm::event::KeyModifiers::NONE,
    }
}

#[test]
fn copying_a_pattern_adds_an_independent_definition_under_a_new_id() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let original = app.selected_pool().unwrap();
    let original_name = app
        .song
        .as_ref()
        .unwrap()
        .pattern(original)
        .unwrap()
        .name
        .clone();
    app.copy_pattern(original);
    let (copy_id, copy_name) = {
        let song = app.song.as_ref().unwrap();
        assert_eq!(song.patterns.len(), 2);
        let copy = song.patterns.last().unwrap();
        assert_ne!(copy.id, original);
        assert_eq!(copy.steps.len(), PATTERN_STEPS);
        (copy.id, copy.name.clone())
    };
    assert_eq!(copy_name, format!("{original_name}*"));
    app.copy_pattern(copy_id);
    let song = app.song.as_ref().unwrap();
    assert_eq!(song.patterns.len(), 3);
    let copy_of_copy = song.patterns.last().unwrap();
    assert_ne!(copy_of_copy.id, copy_id);
    assert!(copy_of_copy.name.ends_with("**"));
    assert_eq!(copy_of_copy.name, format!("{original_name}**"));
}

#[test]
fn deleting_a_referenced_pattern_confirms_then_removes_its_slots() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().unwrap();
    app.song.as_mut().unwrap().arrangement = vec![id, id];
    app.song.as_mut().unwrap().playback.play_start = 0;
    app.song.as_mut().unwrap().playback.play_end = 1;
    app.song_focus = SongPane::Pool;
    app.tab = Tab::Song;
    press(&mut app, KeyCode::Delete);
    assert!(app.dialog.is_some(), "referenced delete asks first");
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    let song = app.song.as_ref().unwrap();
    assert!(song.patterns.is_empty());
    assert!(song.arrangement.is_empty());
    assert_eq!(song.playback.play_start, 0);
    assert_eq!(song.playback.play_end, 0);
}

#[test]
fn a_new_song_and_a_generated_song_store_a_source_list_speed() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    assert!(crate::model::note::SONG_SPEEDS.contains(&app.song.as_ref().unwrap().generator.speed));
    let (patterns, arrangement, speed) = generated_song(&mut app);
    app.apply_generated_song(patterns, arrangement, speed);
    assert!(crate::model::note::SONG_SPEEDS.contains(&app.song.as_ref().unwrap().generator.speed));
}

#[test]
fn the_song_transport_plays_the_explicit_slot_range() {
    let (_directory, mut app, log) = app();
    app.new_song();
    let (patterns, arrangement, speed) = generated_song(&mut app);
    let len = arrangement.len();
    app.apply_generated_song(patterns, arrangement, speed);
    {
        let song = app.song.as_mut().unwrap();
        song.playback.play_start = 1;
        song.playback.play_end = 3;
    }
    log.borrow_mut().clear();
    app.toggle_song_transport();
    let calls = log.borrow();
    let play = calls
        .iter()
        .find_map(|call| match call {
            crate::ui::test_support::Call::Play {
                start_slot,
                end_slot,
                slice_start_tick,
                seek_tick,
                looped,
            } => Some((
                *start_slot,
                *end_slot,
                *slice_start_tick,
                *seek_tick,
                *looped,
            )),
            _ => None,
        })
        .expect("played");
    assert_eq!(play, (1, 3, 0, 0, true));
    assert_eq!(len, app.song.as_ref().unwrap().arrangement.len());
    drop(calls);
    app.stop_transport();
}

#[test]
fn moving_a_range_handle_while_playing_stops_without_restarting() {
    let (_directory, mut app, log) = app();
    app.new_song();
    let (patterns, arrangement, speed) = generated_song(&mut app);
    app.apply_generated_song(patterns, arrangement, speed);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    press(&mut app, KeyCode::Char(' '));
    assert!(app.is_playing());
    app.arrangement_selection = 2;
    log.borrow_mut().clear();
    press_with(&mut app, KeyCode::Right, KeyModifiers::CONTROL);
    assert!(!app.is_playing());
    assert_eq!(app.playing, crate::ui::playback::PlaybackKind::Stopped);
    let calls = log.borrow().clone();
    assert_eq!(
        calls
            .iter()
            .filter(|call| matches!(call, crate::ui::test_support::Call::Stop))
            .count(),
        1,
        "{calls:?}"
    );
    assert!(
        !calls
            .iter()
            .any(|call| matches!(call, crate::ui::test_support::Call::Play { .. })),
        "{calls:?}"
    );
}

#[test]
fn a_range_change_that_changes_nothing_keeps_playing() {
    let (_directory, mut app, log) = app();
    app.new_song();
    let (patterns, arrangement, speed) = generated_song(&mut app);
    app.apply_generated_song(patterns, arrangement, speed);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    press(&mut app, KeyCode::Char(' '));
    assert!(app.is_playing());
    app.arrangement_selection = 0;
    log.borrow_mut().clear();
    press_with(&mut app, KeyCode::Left, KeyModifiers::CONTROL);
    assert!(app.is_playing());
    assert_eq!(app.playing, crate::ui::playback::PlaybackKind::Song);
    let calls = log.borrow().clone();
    assert!(
        !calls
            .iter()
            .any(|call| matches!(call, crate::ui::test_support::Call::Stop)),
        "{calls:?}"
    );
}

#[test]
fn dragging_a_range_handle_while_playing_stops_the_transport() {
    let (_directory, mut app, log) = app();
    app.new_song();
    let (patterns, arrangement, speed) = generated_song(&mut app);
    app.apply_generated_song(patterns, arrangement, speed);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    press(&mut app, KeyCode::Char(' '));
    assert!(app.is_playing());
    crate::ui::test_support::draw(&mut app, 100, 30);
    let (rect, len) = app.range_strip.expect("range strip");
    let (end, width) = {
        let song = app.song.as_ref().unwrap();
        (song.playback.play_end, usize::from(rect.width - 1))
    };
    let cell = |slot: usize| (slot * width / len).min(width);
    let end_cell = cell(end);
    let slot_one_cell = cell(1);
    log.borrow_mut().clear();
    app.handle_mouse(tie_click(rect.x + end_cell as u16, rect.y));
    app.handle_mouse(tie_drag(rect.x + slot_one_cell as u16, rect.y));
    app.handle_mouse(tie_up());
    assert!(!app.is_playing());
    assert_eq!(app.playing, crate::ui::playback::PlaybackKind::Stopped);
    let calls = log.borrow().clone();
    assert!(
        calls
            .iter()
            .any(|call| matches!(call, crate::ui::test_support::Call::Stop)),
        "{calls:?}"
    );
    assert!(
        !calls
            .iter()
            .any(|call| matches!(call, crate::ui::test_support::Call::Play { .. })),
        "{calls:?}"
    );
}

#[test]
fn the_song_page_draws_the_range_handles_above_the_arrangement() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let (patterns, arrangement, speed) = generated_song(&mut app);
    let len = arrangement.len();
    app.apply_generated_song(patterns, arrangement, speed);
    app.tab = Tab::Song;
    let buffer = crate::ui::test_support::draw(&mut app, 100, 30);
    let (rect, slots) = app.range_strip.expect("range strip");
    assert_eq!(slots, len);
    let row = crate::ui::test_support::row_text(&buffer, rect.y);
    let line: String = row
        .chars()
        .skip(usize::from(rect.x))
        .take(usize::from(rect.width))
        .collect();
    assert!(line.contains('S'), "{line}");
    assert!(line.contains('E'), "{line}");
}

#[test]
fn arrangement_insert_duplicate_and_remove_keep_the_references() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().unwrap();
    app.song_focus = SongPane::Arrangement;
    app.insert_arrangement_reference();
    app.insert_arrangement_reference();
    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![id, id]);
    app.arrangement_selection = 0;
    app.duplicate_arrangement_slot();
    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![id, id, id]);
    app.remove_arrangement_slot();
    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![id, id]);
}

#[test]
fn editing_a_shared_pattern_updates_every_arrangement_slot() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().unwrap();
    app.song.as_mut().unwrap().arrangement = vec![id, id, id];
    app.song.as_mut().unwrap().playback.play_end = 2;
    app.song_focus = SongPane::Arrangement;
    app.tab = Tab::Song;

    // Open the shared definition in the tracker and write one melody note.
    crate::ui::tracker::open(&mut app, id, Some(0));
    press(&mut app, KeyCode::Char('c'));
    press(&mut app, KeyCode::Esc);

    let song = app.song.as_ref().unwrap();
    assert_eq!(song.arrangement, vec![id, id, id]);
    for slot in &song.arrangement {
        let pattern = song.pattern(*slot).expect("every slot resolves");
        assert_eq!(
            pattern.steps[0].lane(Lane::Melody).note,
            LaneNote::Pitch(app.input_octave() * 12),
            "the edit lives in the definition every slot references"
        );
    }
}

#[test]
fn deleting_an_unreferenced_pattern_needs_no_confirmation() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    app.song_focus = SongPane::Pool;
    app.tab = Tab::Song;
    press(&mut app, KeyCode::Delete);
    assert!(
        app.dialog.is_none(),
        "an unused pattern deletes immediately"
    );
    assert!(app.song.as_ref().unwrap().patterns.is_empty());
    let song = app.song.as_ref().unwrap();
    assert_eq!(song.playback.play_start, 0);
    assert_eq!(song.playback.play_end, 0);
}

#[test]
fn duplicating_the_last_slot_extends_a_whole_range_so_it_plays() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let (patterns, arrangement, speed) = generated_song(&mut app);
    let len = arrangement.len();
    app.apply_generated_song(patterns, arrangement, speed);
    app.song_focus = SongPane::Arrangement;
    app.arrangement_selection = len - 1;

    app.duplicate_arrangement_slot();
    app.duplicate_arrangement_slot();

    let song = app.song.as_ref().unwrap();
    assert_eq!(song.arrangement.len(), len + 2);
    assert_eq!(
        song.playback.play_end,
        song.arrangement.len() - 1,
        "the appended slots are inside the play range"
    );
}

#[test]
fn inserting_a_reference_inside_the_range_extends_its_end() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let (patterns, arrangement, speed) = generated_song(&mut app);
    let len = arrangement.len();
    app.apply_generated_song(patterns, arrangement, speed);
    app.song.as_mut().unwrap().playback.play_end = 1;
    app.arrangement_selection = 1;

    app.insert_arrangement_reference();

    let song = app.song.as_ref().unwrap();
    assert_eq!(song.arrangement.len(), len + 1);
    assert_eq!(song.playback.play_end, 2);
}

#[test]
fn appending_a_reference_after_a_partial_range_leaves_the_end() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let (patterns, arrangement, speed) = generated_song(&mut app);
    let len = arrangement.len();
    app.apply_generated_song(patterns, arrangement, speed);
    app.song.as_mut().unwrap().playback.play_end = 1;
    app.arrangement_selection = len;

    app.insert_arrangement_reference();

    let song = app.song.as_ref().unwrap();
    assert_eq!(song.arrangement.len(), len + 1);
    assert_eq!(song.playback.play_end, 1);
}

#[test]
fn tab_into_the_arrangement_stops_the_song_transport() {
    let (_directory, mut app, log) = app();
    app.new_song();
    app.new_empty_pattern();
    app.insert_arrangement_reference();
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    press(&mut app, KeyCode::Char(' '));
    assert!(app.is_playing());
    log.borrow_mut().clear();
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.song_focus, SongPane::Arrangement);
    assert!(!app.is_playing());
    assert_eq!(app.playing, crate::ui::playback::PlaybackKind::Stopped);
    let calls = log.borrow().clone();
    assert_eq!(
        calls
            .iter()
            .filter(|call| matches!(call, crate::ui::test_support::Call::Stop))
            .count(),
        1,
        "{calls:?}"
    );
    assert!(
        !calls
            .iter()
            .any(|call| matches!(call, crate::ui::test_support::Call::Play { .. })),
        "{calls:?}"
    );
    assert_eq!(app.status_message(), None);
}

#[test]
fn starting_song_playback_moves_an_arrangement_focus_back_to_the_pool() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    app.insert_arrangement_reference();
    app.tab = Tab::Song;
    app.song_focus = SongPane::Arrangement;
    press(&mut app, KeyCode::Char(' '));
    assert!(app.is_playing());
    assert_eq!(app.song_focus, SongPane::Pool);
}

#[test]
fn p_inserts_the_pool_pattern_into_the_arrangement() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().unwrap();
    assert!(app.song.as_ref().unwrap().arrangement.is_empty());
    app.tab = Tab::Song;
    press(&mut app, KeyCode::Char('p'));
    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![id]);
    press(&mut app, KeyCode::Insert);
    assert_eq!(app.song.as_ref().unwrap().arrangement, vec![id, id]);
}

#[test]
fn clicking_a_slot_row_while_playing_stops_the_song_and_focuses_it() {
    let (_directory, mut app, log) = app();
    app.new_song();
    app.new_empty_pattern();
    app.insert_arrangement_reference();
    app.insert_arrangement_reference();
    assert_eq!(app.song.as_ref().unwrap().arrangement.len(), 2);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.arrangement_selection = 0;
    press(&mut app, KeyCode::Char(' '));
    assert!(app.is_playing());
    log.borrow_mut().clear();
    crate::ui::test_support::draw(&mut app, 100, 30);
    click(&mut app, 60, 8);
    assert_eq!(app.song_focus, SongPane::Arrangement);
    assert_eq!(app.arrangement_selection, 1);
    assert!(!app.is_playing());
    assert_eq!(app.playing, crate::ui::playback::PlaybackKind::Stopped);
    let calls = log.borrow().clone();
    assert_eq!(
        calls
            .iter()
            .filter(|call| matches!(call, crate::ui::test_support::Call::Stop))
            .count(),
        1,
        "{calls:?}"
    );
    assert!(
        !calls
            .iter()
            .any(|call| matches!(call, crate::ui::test_support::Call::Play { .. })),
        "{calls:?}"
    );
    assert_eq!(app.status_message(), None);
}
