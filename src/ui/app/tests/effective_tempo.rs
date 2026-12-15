//! Effective tempo displays: the status-line BPM per playback context, the tracker
//! header at the cursor, and Pattern info's step-0 effective timing line. Every
//! pattern below carries a distinct tempo so an assertion proves which pattern the
//! display resolved: song default 240 raw (120 BPM), first pattern 216 (133),
//! second pattern 288 (100) or 192 (150), preview pattern 288 (100).

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;

use super::{app_with_position, generated, press};
use crate::audio::StepPosition;
use crate::model::ids::PatternId;
use crate::model::song::{PATTERN_STEPS, Pattern};
use crate::model::step::{Meter, Step};
use crate::ui::playback::PlaybackKind;
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;
use crate::ui::test_support::{PositionHandle, draw, row_text};

fn set_playhead(position: &PositionHandle, slot: usize, step: usize) {
    *position.borrow_mut() = Some(StepPosition { slot, step });
}

fn page_text(buffer: &Buffer, height: u16) -> String {
    (0..height)
        .map(|y| row_text(buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A two-pattern song: default 240/4/4/1/16, slot 0 overriding speed at step 0,
/// slot 1 overriding speed at step 1. Returns the pattern ids in arrangement order.
fn two_pattern_song(app: &mut crate::ui::App) -> (PatternId, PatternId) {
    app.new_song();
    app.new_empty_pattern();
    let first = app.selected_pool().expect("a first pool pattern exists");
    app.new_empty_pattern();
    let second = app.selected_pool().expect("a second pool pattern exists");
    let song = app.song.as_mut().unwrap();
    song.generator.speed = 240;
    song.generator.meter = Meter { num: 4, den: 4 };
    song.generator.step = 16;
    song.arrangement = vec![first, second];
    song.playback.play_start = 0;
    song.playback.play_end = 1;
    let earlier = song.patterns.iter_mut().find(|p| p.id == first).unwrap();
    earlier.steps[0].speed = Some(216);
    let target = song.patterns.iter_mut().find(|p| p.id == second).unwrap();
    target.steps[1].speed = Some(288);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(first);
    (first, second)
}

fn start_song_playback(app: &mut crate::ui::App) {
    press(app, KeyCode::Char(' '));
    assert_eq!(app.playing, PlaybackKind::Song, "song playback started");
    assert!(app.is_playing(), "the fake transport is running");
}

#[test]
fn song_playback_status_bpm_resolves_the_playhead_slot_and_step() {
    let (_directory, mut app, _log, position) = app_with_position();
    two_pattern_song(&mut app);
    start_song_playback(&mut app);

    set_playhead(&position, 0, 0);
    assert_eq!(app.transport_summary(), ("133".to_owned(), 0, 0));
    set_playhead(&position, 1, 0);
    assert_eq!(
        app.transport_summary(),
        ("120".to_owned(), 1, 0),
        "slot 1 starts from the song default, not slot 0's override"
    );
    set_playhead(&position, 1, 1);
    assert_eq!(app.transport_summary(), ("100".to_owned(), 1, 1));
    set_playhead(&position, 1, 3);
    assert_eq!(
        app.transport_summary(),
        ("100".to_owned(), 1, 3),
        "the step-1 override persists within the pattern"
    );

    let buffer = draw(&mut app, 120, 30);
    let status = (0..30)
        .map(|y| row_text(&buffer, y))
        .find(|text| text.contains("BPM 100"))
        .expect("the rendered status line");
    assert!(status.contains("slot 1"), "{status}");
    assert!(status.contains("step 3"), "{status}");
}

#[test]
fn song_playhead_out_of_range_or_missing_a_pattern_falls_back_to_the_song_default() {
    let (_directory, mut app, _log, position) = app_with_position();
    two_pattern_song(&mut app);
    start_song_playback(&mut app);

    set_playhead(&position, 9, 3);
    assert_eq!(app.transport_summary(), ("120".to_owned(), 9, 3));

    app.song.as_mut().unwrap().arrangement = vec![999];
    set_playhead(&position, 0, 2);
    assert_eq!(app.transport_summary(), ("120".to_owned(), 0, 2));
}

#[test]
fn tracker_playback_status_bpm_resolves_the_open_tracker_pattern() {
    let (_directory, mut app, _log, position) = app_with_position();
    let (_first, second) = two_pattern_song(&mut app);
    crate::ui::tracker::open(&mut app, second, Some(1));
    press(&mut app, KeyCode::Enter);
    assert_eq!(
        app.playing,
        PlaybackKind::Tracker,
        "tracker playback started"
    );

    // The tracker loop reports slot 0, whose arrangement pattern plays at 133;
    // the status line must resolve the tracker pattern instead.
    set_playhead(&position, 0, 0);
    assert_eq!(app.transport_summary(), ("120".to_owned(), 0, 0));
    set_playhead(&position, 0, 1);
    assert_eq!(app.transport_summary(), ("100".to_owned(), 0, 1));
    set_playhead(&position, 0, 3);
    assert_eq!(app.transport_summary(), ("100".to_owned(), 0, 3));
}

#[test]
fn preview_playback_status_bpm_resolves_the_stored_preview_pattern() {
    let (_directory, mut app, _log, position) = app_with_position();
    app.new_song();
    app.new_empty_pattern();
    let pooled = app.selected_pool().expect("a pool pattern exists");
    {
        let song = app.song.as_mut().unwrap();
        song.generator.speed = 240;
        song.generator.meter = Meter { num: 4, den: 4 };
        song.generator.step = 16;
        // No arrangement at all: the preview resolves its own pattern regardless.
        song.arrangement.clear();
        let pooled_pattern = song.patterns.iter_mut().find(|p| p.id == pooled).unwrap();
        pooled_pattern.steps[0].speed = Some(216);
    }
    let mut steps = vec![Step::empty(); PATTERN_STEPS];
    steps[1].speed = Some(288);
    app.preview = Some(crate::ui::library::PreviewState {
        page: crate::ui::library::Page::Drums,
        item: 0,
        row: 0,
        pattern: Pattern {
            id: 0,
            name: "preview".to_owned(),
            chord_spans: Vec::new(),
            layout: None,
            origin: None,
            steps,
        },
    });
    app.playing = PlaybackKind::Preview;

    set_playhead(&position, 0, 0);
    assert_eq!(app.transport_summary(), ("120".to_owned(), 0, 0));
    set_playhead(&position, 0, 2);
    assert_eq!(
        app.transport_summary(),
        ("100".to_owned(), 0, 2),
        "resolved through the preview pattern, not the arrangement"
    );
}

#[test]
fn stopped_status_bpm_uses_arrangement_slot_zero_step_zero() {
    let (_directory, mut app, _log, _position) = app_with_position();
    two_pattern_song(&mut app);
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert_eq!(app.transport_summary(), ("133".to_owned(), 0, 0));
}

#[test]
fn stopped_status_bpm_falls_back_without_slots_and_dashes_without_a_song() {
    let (_directory, mut app, _log, _position) = app_with_position();
    app.song = None;
    assert_eq!(
        app.transport_summary(),
        ("-".to_owned(), 0, 0),
        "no open song shows a dash"
    );

    app.new_song();
    let song = app.song.as_mut().unwrap();
    song.generator.speed = 240;
    song.arrangement.clear();
    assert_eq!(app.transport_summary(), ("120".to_owned(), 0, 0));
}

/// The tracker header's tempo segment, from `tempo` to the end of its row.
fn tempo_segment(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 160, 40);
    let row = (0..40)
        .map(|y| row_text(&buffer, y))
        .find(|text| text.contains("tempo "))
        .expect("the tracker header row");
    row[row.find("tempo ").unwrap()..]
        .split('│')
        .next()
        .expect("the segment before the border")
        .trim()
        .to_owned()
}

/// A one-pattern song with the given step-0/step-2 overrides, opened in the tracker.
fn open_custom_tracker(app: &mut crate::ui::App, tune: impl FnOnce(&mut Pattern)) -> PatternId {
    app.new_song();
    app.new_empty_pattern();
    let id = app.selected_pool().expect("a pool pattern exists");
    let song = app.song.as_mut().unwrap();
    song.generator.speed = 240;
    song.generator.meter = Meter { num: 4, den: 4 };
    song.generator.step = 16;
    song.arrangement = vec![id];
    song.playback.play_start = 0;
    song.playback.play_end = 0;
    tune(song.patterns.iter_mut().find(|p| p.id == id).unwrap());
    crate::ui::tracker::open(app, id, None);
    id
}

#[test]
fn tracker_header_shows_cursor_effective_timing_with_the_song_default_only_when_it_differs() {
    let (_directory, mut app, _log, _position) = app_with_position();
    open_custom_tracker(&mut app, |pattern| {
        pattern.steps[0].speed = Some(192);
        pattern.steps[0].meter = Some(Meter { num: 3, den: 4 });
        pattern.steps[0].step = Some(8);
        pattern.steps[2].speed = Some(288);
    });

    assert_eq!(tempo_segment(&mut app), "tempo 150 bpm 3/4 1/8 (song 120)");
    app.tracker.as_mut().unwrap().cursor_step = 2;
    assert_eq!(
        tempo_segment(&mut app),
        "tempo 100 bpm 3/4 1/8 (song 120)",
        "meter and step note persist within the pattern like speed"
    );
}

#[test]
fn tracker_header_at_the_song_default_has_no_song_qualifier() {
    let (_directory, mut app, _log, _position) = app_with_position();
    open_custom_tracker(&mut app, |_pattern| {});
    let segment = tempo_segment(&mut app);
    assert_eq!(segment, "tempo 120 bpm 4/4 1/16");
    assert!(
        !segment.contains("(song"),
        "no qualifier at the song default"
    );
}

#[test]
fn tracker_header_on_the_pad_row_uses_the_step_15_effective_timing() {
    let (_directory, mut app, _log, _position) = app_with_position();
    open_custom_tracker(&mut app, |pattern| {
        pattern.steps[14].speed = Some(288);
        pattern.steps[15].speed = Some(360);
        pattern.steps[15].meter = Some(Meter { num: 3, den: 4 });
        pattern.steps[15].step = Some(8);
    });
    app.tracker.as_mut().unwrap().cursor_step = 16;
    assert_eq!(tempo_segment(&mut app), "tempo 80 bpm 3/4 1/8 (song 120)");
}

#[test]
fn tracker_grid_params_and_header_agree_at_the_cursor_step() {
    let (_directory, mut app, _log, _position) = app_with_position();
    open_custom_tracker(&mut app, |pattern| {
        pattern.steps[2].speed = Some(192);
        pattern.steps[2].meter = Some(Meter { num: 3, den: 4 });
        pattern.steps[2].step = Some(8);
    });
    let tracker = app.tracker.as_mut().unwrap();
    tracker.cursor_step = 2;
    tracker.column = 0;

    assert_eq!(tempo_segment(&mut app), "tempo 150 bpm 3/4 1/8 (song 120)");

    let buffer = draw(&mut app, 160, 40);
    let grid_row = (0..40)
        .map(|y| row_text(&buffer, y))
        .find(|text| text.contains("02") && text.contains('|') && text.contains("150"))
        .expect("the step-2 grid row");
    assert!(grid_row.contains("3/4"), "{grid_row}");
    assert!(grid_row.contains("1/8"), "{grid_row}");

    press(&mut app, KeyCode::Char(';'));
    assert!(
        app.tracker.as_ref().unwrap().params.is_some(),
        "params opens"
    );
    let text = page_text(&draw(&mut app, 160, 40), 40);
    for line in text.lines().filter(|line| {
        (line.contains("BPM") || line.contains("Beat") || line.contains("Tick"))
            && !line.contains("8bit BGM rat")
    }) {
        if line.contains("BPM") && line.contains("Beat") {
            continue; // the grid heading shares these words without values
        }
        let expected = if line.contains("BPM") {
            "150"
        } else if line.contains("Beat") {
            "3/4"
        } else {
            "1/8"
        };
        assert!(line.contains(expected), "params row agrees: {line}");
    }
}

#[test]
fn pool_and_anchored_tracker_headers_agree_after_per_pattern_reset() {
    let (_directory, mut app, _log, _position) = app_with_position();
    app.new_song();
    app.new_empty_pattern();
    let first = app.selected_pool().expect("a first pool pattern exists");
    app.new_empty_pattern();
    let second = app.selected_pool().expect("a second pool pattern exists");
    {
        let song = app.song.as_mut().unwrap();
        song.generator.speed = 240;
        song.generator.meter = Meter { num: 4, den: 4 };
        song.generator.step = 16;
        song.arrangement = vec![first, second];
        song.playback.play_start = 0;
        song.playback.play_end = 1;
        let earlier = song.patterns.iter_mut().find(|p| p.id == first).unwrap();
        earlier.steps[0].speed = Some(216);
        earlier.steps[0].meter = Some(Meter { num: 3, den: 4 });
        earlier.steps[0].step = Some(8);
        let target = song.patterns.iter_mut().find(|p| p.id == second).unwrap();
        target.steps[2].speed = Some(192);
    }

    crate::ui::tracker::open(&mut app, second, None);
    app.tracker.as_mut().unwrap().cursor_step = 2;
    let pool = tempo_segment(&mut app);
    assert_eq!(pool, "tempo 150 bpm 4/4 1/16 (song 120)");
    press(&mut app, KeyCode::Esc);

    crate::ui::tracker::open(&mut app, second, Some(1));
    app.tracker.as_mut().unwrap().cursor_step = 2;
    assert_eq!(
        tempo_segment(&mut app),
        pool,
        "the earlier slot's overrides do not leak into the anchored header"
    );
}

/// Open the Pattern info popup, read the page, and close it again with `Esc`.
fn info_popup_text(app: &mut crate::ui::App) -> String {
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    press(app, KeyCode::Char('i'));
    assert!(app.song_info, "the popup opens");
    let text = page_text(&draw(app, 100, 30), 30);
    press(app, KeyCode::Esc);
    assert!(!app.song_info, "Esc closes the popup");
    text
}

#[test]
fn pattern_info_shows_effective_step_zero_timing_for_a_generated_pattern() {
    let (_directory, mut app, _log, _position) = app_with_position();
    generated(&mut app);
    {
        let song = app.song.as_mut().expect("song");
        // Song default 240/4/4/1/16 (120), origin snapshot 360/2/4/1/4 (80),
        // step-0 override 192/3/4/1/8 (150): three distinct timings.
        song.generator.speed = 240;
        song.generator.meter = Meter { num: 4, den: 4 };
        song.generator.step = 16;
        let pattern = &mut song.patterns[0];
        let origin = pattern.origin.as_mut().expect("generated origin");
        origin.params.speed = 360;
        origin.params.meter = Meter { num: 2, den: 4 };
        origin.params.step = 4;
        pattern.steps[0].speed = Some(192);
        pattern.steps[0].meter = Some(Meter { num: 3, den: 4 });
        pattern.steps[0].step = Some(8);
    }

    let text = info_popup_text(&mut app);
    assert!(text.contains("origin generated"), "{text}");
    assert!(
        text.contains("effective tempo 150 bpm  3/4 1/8"),
        "the effective step-0 line resolves the override: {text}"
    );
    assert!(!text.contains("effective tempo 120"), "{text}");
    assert!(!text.contains("effective tempo 80"), "{text}");
    assert!(
        text.contains("speed 360"),
        "origin snapshot unchanged: {text}"
    );
    assert!(
        text.contains("meter 2/4  step 4"),
        "origin snapshot unchanged: {text}"
    );
}

#[test]
fn pattern_info_shows_effective_step_zero_timing_for_a_hand_made_pattern() {
    let (_directory, mut app, _log, _position) = app_with_position();
    app.new_song();
    app.new_empty_pattern();
    {
        let song = app.song.as_mut().unwrap();
        song.generator.speed = 240;
        song.generator.meter = Meter { num: 4, den: 4 };
        song.generator.step = 16;
        let pattern = song.patterns.first_mut().expect("the new pattern");
        pattern.steps[0].speed = Some(288);
    }

    let text = info_popup_text(&mut app);
    assert!(
        text.contains("hand-made pattern - no generator settings"),
        "{text}"
    );
    assert!(
        text.contains("effective tempo 100 bpm  4/4 1/16"),
        "hand-made patterns show effective timing too: {text}"
    );
}
