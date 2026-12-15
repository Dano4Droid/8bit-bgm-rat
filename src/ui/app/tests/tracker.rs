//! Tracker grid editing: entry, range operations, the tone editor, undo labels and
//! dirty/save for one pattern.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, lane, open_tracker, press, press_with};
use crate::model::note::LaneNote;
use crate::model::step::{Lane, LaneStep, Meter};
use crate::ui::test_support::Call;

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
    assert_eq!(app.undo.len(), crate::ui::undo::UNDO_CAP);
    assert_eq!(crate::ui::undo::UNDO_CAP, 100);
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
fn the_lane_headings_line_up_with_the_step_rows() {
    use crate::ui::test_support::{draw, row_text};

    let (_directory, mut app, _log) = app();
    let _id = open_tracker(&mut app);
    let buffer = draw(&mut app, 120, 30);

    let mut header = None;
    let mut step_row = None;
    for y in 0..30 {
        let text = row_text(&buffer, y);
        if header.is_none() {
            if text.contains("| melody") {
                header = Some(text);
            }
            continue;
        }
        if text.matches('|').count() == 4 && text.contains("4/4") {
            step_row = Some(text);
            break;
        }
    }
    let pipes = |text: &str| -> Vec<usize> {
        text.char_indices()
            .filter(|(_, character)| *character == '|')
            .map(|(index, _)| index)
            .collect()
    };
    let header = header.expect("lane headings row");
    let step_row = step_row.expect("first step row");
    assert_eq!(pipes(&header).len(), 4, "{header}");
    assert_eq!(
        pipes(&header),
        pipes(&step_row),
        "{header:?} vs {step_row:?}"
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
fn pool_and_anchored_tracker_timing_agree_while_anchored_lane_state_carries() {
    use crate::ui::test_support::{draw, row_text};

    let (_directory, mut app, _log) = app();
    app.new_song();
    app.new_empty_pattern();
    let first = app.selected_pool().expect("a first pool pattern exists");
    app.new_empty_pattern();
    let second = app.selected_pool().expect("a second pool pattern exists");
    {
        let song = app.song.as_mut().unwrap();
        // Song default 240 raw = 120 BPM, 4/4, 1/16.
        song.generator.speed = 240;
        song.arrangement = vec![first, second];
        song.playback.play_start = 0;
        song.playback.play_end = 1;
        let earlier = song
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == first)
            .unwrap();
        earlier.steps[0].speed = Some(216);
        earlier.steps[0].meter = Some(Meter { num: 3, den: 4 });
        earlier.steps[0].step = Some(8);
        earlier.steps[0].melody.volume = Some(6);
        earlier.steps[0].melody.gate = Some(9);
        let target = song
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == second)
            .unwrap();
        // The target's own override at step 2 (192 raw = 150 BPM) persists
        // forward through its later steps.
        target.steps[2].speed = Some(192);
    }

    let timing_rows = |app: &mut crate::ui::App| -> Vec<String> {
        let buffer = draw(app, 120, 30);
        (0..30)
            .map(|y| row_text(&buffer, y))
            .filter(|text| {
                // Step rows carry the four lane separators; the header (which
                // also mentions the step note) carries none.
                text.matches('|').count() >= 4
                    && text
                        .split('|')
                        .next()
                        .is_some_and(|head| head.contains("1/"))
            })
            .collect()
    };
    let heads = |rows: &[String]| -> Vec<String> {
        rows.iter()
            .map(|row| row.split('|').next().unwrap().to_owned())
            .collect()
    };
    let melody_controls = |row: &str| -> Vec<String> {
        row.split('|')
            .nth(1)
            .expect("a melody cell")
            .split_whitespace()
            .map(str::to_owned)
            .collect()
    };

    // Pool-opened: timing resolves from the song defaults through the target
    // pattern's own steps; no earlier slot exists to leak from.
    crate::ui::tracker::open(&mut app, second, None);
    let pool_rows = timing_rows(&mut app);
    assert_eq!(
        pool_rows.len(),
        16,
        "one timing row per step: {pool_rows:?}"
    );
    let pool_heads = heads(&pool_rows);
    for head in &pool_heads[..2] {
        assert!(head.contains("120"), "song default BPM at step: {head}");
        assert!(head.contains("4/4"), "song default meter at step: {head}");
        assert!(head.contains("1/16"), "song default step note: {head}");
    }
    for head in &pool_heads[2..] {
        assert!(head.contains("150"), "own step-2 override persists: {head}");
        assert!(head.contains("1/16"), "step note stays default: {head}");
    }
    // Pool lane state starts from the defaults (volume 7, gate 16).
    let pool_melody = melody_controls(&pool_rows[0]);
    assert_eq!(pool_melody[1], "7");
    assert_eq!(pool_melody[2], "16");
    press(&mut app, KeyCode::Esc);
    assert!(app.tracker.is_none(), "tracker closes before reopening");

    // Arrangement-anchored at slot 1: the earlier slot's speed/meter/step
    // overrides (133 BPM, 3/4, 1/8) must not leak in, so timing is identical
    // to pool mode, while its lane controls (volume 6, gate 9) still carry.
    crate::ui::tracker::open(&mut app, second, Some(1));
    let anchored_rows = timing_rows(&mut app);
    assert_eq!(anchored_rows.len(), 16);
    assert_eq!(
        heads(&anchored_rows),
        pool_heads,
        "anchored and pool timing agree at every step"
    );
    let anchored_melody = melody_controls(&anchored_rows[0]);
    assert_eq!(anchored_melody[1], "6", "lane volume carries from slot 0");
    assert_eq!(anchored_melody[2], "9", "lane gate carries from slot 0");
}
