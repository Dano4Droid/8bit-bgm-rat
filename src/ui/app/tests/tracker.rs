//! Tracker grid editing, range operations, the tone editor, undo labels and dirty/save.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, press, press_with};
use crate::model::note::LaneNote;
use crate::model::step::{Lane, LaneStep};
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;
use crate::ui::test_support::{Call, draw, row_text};

fn open_tracker(app: &mut crate::ui::App) -> u64 {
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().unwrap();
    app.song.as_mut().unwrap().arrangement = vec![id];
    app.song.as_mut().unwrap().playback.play_start = 0;
    app.song.as_mut().unwrap().playback.play_end = 0;
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(id);
    press(app, KeyCode::Enter);
    assert!(app.tracker.is_some(), "tracker opens from the pool");
    app.undo.clear();
    app.redo.clear();
    id
}

fn lane(app: &crate::ui::App, id: u64, step: usize, lane: Lane) -> LaneStep {
    app.song.as_ref().unwrap().pattern(id).unwrap().steps[step]
        .lane(lane)
        .to_owned()
}

#[test]
fn a_note_key_writes_the_input_octave_pitch_and_advances() {
    let (_directory, mut app, log) = app();
    let _id = open_tracker(&mut app);
    log.borrow_mut().clear();

    press(&mut app, KeyCode::Char('c'));
    let id = app.tracker.as_ref().unwrap().pattern_id;
    assert_eq!(lane(&app, id, 0, Lane::Melody).note, LaneNote::Pitch(24));
    assert_eq!(app.tracker.as_ref().unwrap().cursor_step, 1);
    assert_eq!(log.borrow().as_slice(), &[Call::Note(24, 0)]);
    assert!(app.is_dirty());

    press_with(&mut app, KeyCode::Right, KeyModifiers::ALT);
    press(&mut app, KeyCode::Char('f'));
    assert_eq!(lane(&app, id, 1, Lane::Melody).note, LaneNote::Pitch(37));
}

#[test]
fn drums_entry_writes_a_matching_key_and_ignores_an_unmapped_one() {
    let (_directory, mut app, log) = app();
    let _id = open_tracker(&mut app);
    let id = app.tracker.as_ref().unwrap().pattern_id;
    app.tracker.as_mut().unwrap().column = 4;
    assert_eq!(
        app.tracker.as_ref().unwrap().cursor_lane(),
        Some(Lane::Drums)
    );
    log.borrow_mut().clear();

    press(&mut app, KeyCode::Char('1'));
    assert_eq!(
        lane(&app, id, 0, Lane::Drums).note,
        LaneNote::DrumKey(crate::model::note::DrumKey::new(1).unwrap())
    );
    assert_eq!(app.tracker.as_ref().unwrap().cursor_step, 1);
    assert_eq!(log.borrow().len(), 1);

    press(&mut app, KeyCode::Char('8'));
    assert_eq!(lane(&app, id, 1, Lane::Drums).note, LaneNote::Hold);
    assert_eq!(app.tracker.as_ref().unwrap().cursor_step, 1);
}

#[test]
fn space_writes_a_hold_and_rest_and_backspace_clear_the_lane_cell() {
    let (_directory, mut app, _log) = app();
    let _id = open_tracker(&mut app);
    let id = app.tracker.as_ref().unwrap().pattern_id;
    press(&mut app, KeyCode::Char('c'));
    press(&mut app, KeyCode::Char('r'));
    assert_eq!(lane(&app, id, 1, Lane::Melody).note, LaneNote::Rest);
    assert_eq!(app.tracker.as_ref().unwrap().cursor_step, 2);
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(lane(&app, id, 1, Lane::Melody), LaneStep::hold());
    assert_eq!(app.tracker.as_ref().unwrap().cursor_step, 0);

    app.song
        .as_mut()
        .unwrap()
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .unwrap()
        .steps[3]
        .melody = LaneStep {
        note: LaneNote::Pitch(30),
        tone: Some(4),
        volume: Some(6),
        gate: Some(10),
    };
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(lane(&app, id, 4, Lane::Melody).note, LaneNote::Hold);
}

#[test]
fn range_mode_backspace_deletes_the_block_but_keeps_step_zero_timing() {
    let (_directory, mut app, _log) = app();
    let _id = open_tracker(&mut app);
    let id = app.tracker.as_ref().unwrap().pattern_id;
    {
        let pattern = app
            .song
            .as_mut()
            .unwrap()
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .unwrap();
        pattern.steps[0].speed = Some(200);
        pattern.steps[0].melody = LaneStep::pitch(30);
        pattern.steps[1].speed = Some(210);
        pattern.steps[2].melody = LaneStep::pitch(31);
    }
    app.tracker.as_mut().unwrap().range_anchor = Some((0, 0));
    app.tracker.as_mut().unwrap().cursor_step = 2;
    press(&mut app, KeyCode::Backspace);
    let pattern = app.song.as_ref().unwrap().pattern(id).unwrap();
    assert_eq!(
        pattern.steps[0].speed,
        Some(200),
        "step 0 timing is preserved"
    );
    assert_eq!(pattern.steps[0].melody.note, LaneNote::Hold);
    assert_eq!(pattern.steps[1].speed, None);
    assert_eq!(pattern.steps[2].melody.note, LaneNote::Hold);
    assert!(app.tracker.as_ref().unwrap().range_anchor.is_none());
}

#[test]
fn a_tone_editor_wave_backspace_selects_pulse_and_one_session_pushes_once() {
    let (_directory, mut app, _log) = app();
    let _id = open_tracker(&mut app);
    assert_eq!(app.undo.len(), 0);
    press(&mut app, KeyCode::Tab);
    assert!(app.tracker.as_ref().unwrap().tone.editing);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Backspace);
    let tone_id = app.tracker.as_ref().unwrap().tone.tone_id;
    let wave = app
        .song
        .as_ref()
        .unwrap()
        .libraries
        .tone(tone_id)
        .unwrap()
        .wave;
    assert_eq!(wave, crate::model::tone::Wave::Pulse);
    assert_eq!(app.undo.len(), 1, "one snapshot for the session");

    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Right);
    assert_eq!(app.undo.len(), 1, "later edits coalesce into the session");
    press(&mut app, KeyCode::Esc);
}

#[test]
fn the_params_popup_edits_from_the_resolved_baseline() {
    let (_directory, mut app, _log) = app();
    let _id = open_tracker(&mut app);
    let id = app.tracker.as_ref().unwrap().pattern_id;
    press(&mut app, KeyCode::Char(';'));
    let params = app.tracker.as_ref().unwrap().params.unwrap();
    assert_eq!(params.row, 1, "a lane popup opens on Volume");
    press(&mut app, KeyCode::Left);
    assert_eq!(lane(&app, id, 0, Lane::Melody).volume, Some(6));
    press(&mut app, KeyCode::Esc);

    press(&mut app, KeyCode::Char('@'));
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Left);
    assert!(lane(&app, id, 0, Lane::Melody).tone.is_some());
    press(&mut app, KeyCode::Tab);
    assert!(app.tracker.as_ref().unwrap().tone.editing);
    assert!(app.tracker.as_ref().unwrap().params.is_none());
}

#[test]
fn undo_restores_snapshots_labels_the_result_and_stops_at_one_hundred() {
    let (_directory, mut app, _log) = app();
    let _id = open_tracker(&mut app);
    press(&mut app, KeyCode::Char('c'));
    assert_eq!(app.undo.len(), 1);
    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(app.status_message(), Some("Undone"));
    let id = app.tracker.as_ref().unwrap().pattern_id;
    assert_eq!(lane(&app, id, 0, Lane::Melody), LaneStep::hold());

    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(app.status_message(), Some("Cannot undo"));

    for _ in 0..105 {
        app.push_undo();
    }
    assert!(app.undo.len() <= crate::ui::undo::UNDO_CAP);
}

#[test]
fn copy_and_transpose_push_no_undo_snapshot() {
    let (_directory, mut app, _log) = app();
    let _id = open_tracker(&mut app);
    press(&mut app, KeyCode::Char('c'));
    let depth = app.undo.len();
    app.tracker.as_mut().unwrap().cursor_step = 0;
    press_with(&mut app, KeyCode::Char('c'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Char('o'));
    let id = app.tracker.as_ref().unwrap().pattern_id;
    assert_eq!(lane(&app, id, 0, Lane::Melody).note, LaneNote::Pitch(25));
    assert_eq!(app.undo.len(), depth);
}

#[test]
fn weight_and_start_row_bindings_and_regenerate_replace_the_pattern() {
    let (_directory, mut app, _log) = app();
    let _id = open_tracker(&mut app);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    press_with(&mut app, KeyCode::Enter, KeyModifiers::CONTROL);
    assert_eq!(app.tracker.as_ref().unwrap().start_row, Some(2));
    press_with(&mut app, KeyCode::Up, KeyModifiers::CONTROL);
    assert_eq!(app.tracker.as_ref().unwrap().cursor_step, 0);

    let id = app.tracker.as_ref().unwrap().pattern_id;
    let before = app.song.as_ref().unwrap().pattern(id).unwrap().clone();
    press_with(&mut app, KeyCode::Char('r'), KeyModifiers::CONTROL);
    let after = app.song.as_ref().unwrap().pattern(id).unwrap().clone();
    assert_ne!(after.steps, before.steps);
    assert!(after.origin.is_some());
    assert!(app.is_dirty());
}

#[test]
fn the_tracker_transport_passes_the_start_row_slice_and_cursor_seek() {
    let (_directory, mut app, log) = app();
    let _id = open_tracker(&mut app);
    let compiled = {
        let song = app.song.as_ref().unwrap();
        let tracker = app.tracker.as_ref().unwrap();
        let mut one_bar = song.clone();
        one_bar.patterns = vec![song.pattern(tracker.pattern_id).unwrap().clone()];
        one_bar.arrangement = vec![tracker.pattern_id];
        crate::tracker::compile::compile(&one_bar).unwrap()
    };
    let start_tick = compiled.step_tick_offsets[4];
    let cursor_tick = compiled.step_tick_offsets[6];
    app.tracker.as_mut().unwrap().start_row = Some(4);
    app.tracker.as_mut().unwrap().cursor_step = 6;
    log.borrow_mut().clear();
    press(&mut app, KeyCode::Enter);
    let calls = log.borrow();
    let play = calls
        .iter()
        .find_map(|call| match call {
            Call::Play {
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
        .expect("tracker played");
    assert_eq!(play, (0, 0, start_tick, cursor_tick - start_tick, true));
    drop(calls);
    app.refresh_playback_view();
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.tracker.as_ref().unwrap().cursor_step, 0);
}

#[test]
fn step_fifteen_does_not_advance_and_the_pad_row_refuses_writes() {
    let (_directory, mut app, _log) = app();
    let _id = open_tracker(&mut app);
    let id = app.tracker.as_ref().unwrap().pattern_id;
    app.tracker.as_mut().unwrap().cursor_step = 15;
    press(&mut app, KeyCode::Char('c'));
    assert_eq!(lane(&app, id, 15, Lane::Melody).note, LaneNote::Pitch(24));
    assert_eq!(app.tracker.as_ref().unwrap().cursor_step, 15);

    press(&mut app, KeyCode::Down);
    assert_eq!(app.tracker.as_ref().unwrap().cursor_step, 16, "pad row");
    press(&mut app, KeyCode::Char('c'));
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.tracker.as_ref().unwrap().cursor_step, 16);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(app.tracker.as_ref().unwrap().cursor_step, 15);
    assert_eq!(lane(&app, id, 15, Lane::Melody).note, LaneNote::Pitch(24));
}

#[test]
fn drums_hex_letters_b_c_and_f_reach_instruments_above_ten() {
    let (_directory, mut app, _log) = app();
    let _id = open_tracker(&mut app);
    let id = app.tracker.as_ref().unwrap().pattern_id;
    app.song
        .as_mut()
        .unwrap()
        .libraries
        .instruments
        .push(crate::model::instrument::Instrument {
            id: 99,
            key: 12,
            abbr: "CB".into(),
            name: "Cowbell".into(),
            wave: crate::model::tone::Wave::Noise,
            notes: vec![40],
            decay: 4,
            sustain: 0,
            velocity: 80,
        });
    app.tracker.as_mut().unwrap().column = 4;
    app.tracker.as_mut().unwrap().cursor_step = 0;
    press(&mut app, KeyCode::Char('c'));
    assert_eq!(
        lane(&app, id, 0, Lane::Drums).note,
        LaneNote::DrumKey(crate::model::note::DrumKey::new(12).unwrap())
    );
}

#[test]
fn paste_moves_the_block_to_the_cursor_lane_and_refuses_overflow_whole() {
    let (_directory, mut app, _log) = app();
    let _id = open_tracker(&mut app);
    let id = app.tracker.as_ref().unwrap().pattern_id;
    press(&mut app, KeyCode::Char('c'));
    app.tracker.as_mut().unwrap().cursor_step = 0;
    app.tracker.as_mut().unwrap().column = 1;
    press_with(&mut app, KeyCode::Char('c'), KeyModifiers::CONTROL);
    app.tracker.as_mut().unwrap().column = 2;
    press_with(&mut app, KeyCode::Char('v'), KeyModifiers::CONTROL);
    assert_eq!(lane(&app, id, 0, Lane::Melody).note, LaneNote::Pitch(24));
    assert_eq!(lane(&app, id, 0, Lane::Bass).note, LaneNote::Pitch(24));

    {
        let pattern = app
            .song
            .as_mut()
            .unwrap()
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == id)
            .unwrap();
        pattern.steps[14].melody = LaneStep::pitch(30);
        pattern.steps[15].melody = LaneStep::pitch(31);
    }
    app.tracker.as_mut().unwrap().column = 1;
    app.tracker.as_mut().unwrap().range_anchor = Some((1, 14));
    app.tracker.as_mut().unwrap().cursor_step = 15;
    press_with(&mut app, KeyCode::Char('c'), KeyModifiers::CONTROL);
    let depth = app.undo.len();
    app.tracker.as_mut().unwrap().range_anchor = None;
    press_with(&mut app, KeyCode::Char('v'), KeyModifiers::CONTROL);
    assert_eq!(app.status_message(), Some("Cannot paste"));
    assert_eq!(lane(&app, id, 15, Lane::Melody).note, LaneNote::Pitch(31));
    assert_eq!(app.undo.len(), depth);
}

#[test]
fn the_tracker_and_song_page_render_inside_the_content_area() {
    let (_directory, mut app, _log) = app();
    let _id = open_tracker(&mut app);
    let buffer = draw(&mut app, 100, 30);
    let content: String = (2u16..26).map(|y| row_text(&buffer, y)).collect();
    assert!(content.contains("Tracker"), "{content}");
    assert!(content.contains("melody"), "{content}");
    assert!(content.contains("song"), "{content}");
    assert!(row_text(&buffer, 26).contains('▄'), "strip stays visible");

    press(&mut app, KeyCode::Esc);
    assert!(app.tracker.is_none());
    let buffer = draw(&mut app, 100, 30);
    let content: String = (2u16..26).map(|y| row_text(&buffer, y)).collect();
    assert!(content.contains("Pattern pool"), "{content}");
    assert!(content.contains("Arrangement"), "{content}");
    assert!(content.contains("play 0-0"), "{content}");
}

#[test]
fn a_drum_entry_does_not_audition_during_playback_through_the_tracker_transport() {
    let (_directory, mut app, log) = app();
    let _id = open_tracker(&mut app);
    app.tracker.as_mut().unwrap().column = 4;
    press(&mut app, KeyCode::Enter);
    assert!(app.is_playing(), "tracker loop started");
    log.borrow_mut().clear();
    press(&mut app, KeyCode::Char('1'));
    let id = app.tracker.as_ref().unwrap().pattern_id;
    assert_eq!(lane(&app, id, 0, Lane::Drums).note, LaneNote::Hold);
    assert!(
        log.borrow()
            .iter()
            .all(|call| !matches!(call, Call::Instrument(..)))
    );
    press(&mut app, KeyCode::Enter);
}
