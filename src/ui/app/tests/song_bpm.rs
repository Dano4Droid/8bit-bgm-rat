//! Song-page BPM shortcut (`t` / `Shift+T`): cycles only the song-default
//! tempo through the generator's allowed speeds, as one undoable dirty edit
//! per press, stopping song playback and leaving explicit per-pattern tempo
//! overrides untouched.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, generated, open_tracker, press, press_with};
use crate::model::ids::PatternId;
use crate::model::note::SONG_SPEEDS;
use crate::ui::playback::PlaybackKind;
use crate::ui::screen::Tab;
use crate::ui::song::SongPane;
use crate::ui::test_support::{Call, draw, row_text};
use crate::ui::tracker::{bpm, effective_timing};

/// The song-default raw speed.
fn speed(app: &crate::ui::App) -> u16 {
    app.song.as_ref().expect("a song is open").generator.speed
}

/// A clean-slate Song page at the given raw speed and preset shortcut.
fn song_at(app: &mut crate::ui::App, raw: u16) {
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    let song = app.song.as_mut().expect("a song is open");
    song.generator.speed = raw;
    song.generator.preset = Some(7);
    app.mark_edited();
    app.dirty = false;
    app.undo.clear();
    app.redo.clear();
}

/// A two-pattern song: default 240 raw (120 BPM), the first pattern inheriting
/// every step timing, the second overriding speed at step 0 (288 raw, 100 BPM).
fn two_pattern_song(app: &mut crate::ui::App) -> (PatternId, PatternId) {
    app.new_song();
    app.new_empty_pattern();
    let inherited = app.selected_pool().expect("a first pool pattern exists");
    app.new_empty_pattern();
    let explicit = app.selected_pool().expect("a second pool pattern exists");
    let song = app.song.as_mut().unwrap();
    song.generator.speed = 240;
    song.generator.preset = Some(7);
    song.arrangement = vec![inherited, explicit];
    song.playback.play_start = 0;
    song.playback.play_end = 1;
    let target = song.patterns.iter_mut().find(|p| p.id == explicit).unwrap();
    target.steps[0].speed = Some(288);
    app.mark_edited();
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    app.pool_selection = Some(inherited);
    app.dirty = false;
    app.undo.clear();
    app.redo.clear();
    (inherited, explicit)
}

/// The first Song-page header line (the pool/arrangement counts line).
fn header_line(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 100, 30);
    (0..30)
        .map(|y| row_text(&buffer, y))
        .find(|row| row.contains("pattern pool"))
        .expect("the Song page header is drawn")
}

#[test]
fn t_cycles_forward_through_every_allowed_bpm_and_wraps() {
    let (_directory, mut app, _log) = app();
    song_at(&mut app, 360);
    for (index, expected_bpm) in [92, 104, 120, 133, 150, 171, 184, 80].iter().enumerate() {
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(
            speed(&app),
            SONG_SPEEDS[(index + 1) % SONG_SPEEDS.len()],
            "forward step {index}"
        );
        assert_eq!(bpm(speed(&app)), *expected_bpm);
        assert_eq!(
            app.status_message(),
            Some(format!("BPM {expected_bpm}").as_str())
        );
    }
}

#[test]
fn shift_t_cycles_backward_through_every_allowed_bpm_and_wraps() {
    let (_directory, mut app, _log) = app();
    song_at(&mut app, 360);
    for expected_bpm in [184, 171, 150, 133, 120, 104, 92, 80] {
        press_with(&mut app, KeyCode::Char('T'), KeyModifiers::SHIFT);
        assert_eq!(bpm(speed(&app)), expected_bpm);
        assert_eq!(
            app.status_message(),
            Some(format!("BPM {expected_bpm}").as_str())
        );
    }
}

#[test]
fn bpm_shortcut_works_from_either_pane_focus() {
    let (_directory, mut app, _log) = app();
    song_at(&mut app, 240);

    press(&mut app, KeyCode::Char('t'));
    assert_eq!(speed(&app), 216, "pool focus cycles forward");

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.song_focus, SongPane::Arrangement);
    press(&mut app, KeyCode::Char('t'));
    assert_eq!(speed(&app), 192, "arrangement focus cycles forward");

    press_with(&mut app, KeyCode::Char('T'), KeyModifiers::SHIFT);
    assert_eq!(speed(&app), 216, "arrangement focus cycles backward");

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.song_focus, SongPane::Pool);
    press_with(&mut app, KeyCode::Char('T'), KeyModifiers::SHIFT);
    assert_eq!(speed(&app), 240, "pool focus cycles backward");
}

#[test]
fn shift_t_accepts_the_shift_g_event_forms_and_rejects_ctrl_and_alt() {
    let (_directory, mut app, _log) = app();
    for (code, modifiers) in [
        (KeyCode::Char('T'), KeyModifiers::SHIFT),
        (KeyCode::Char('T'), KeyModifiers::NONE),
        (KeyCode::Char('t'), KeyModifiers::SHIFT),
    ] {
        song_at(&mut app, 240);
        press_with(&mut app, code, modifiers);
        assert_eq!(
            speed(&app),
            276,
            "Shift+T reports as {code:?} with {modifiers:?} and cycles backward"
        );
    }

    for (code, modifiers) in [
        (KeyCode::Char('t'), KeyModifiers::CONTROL),
        (
            KeyCode::Char('T'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        ),
        (KeyCode::Char('t'), KeyModifiers::ALT),
        (KeyCode::Char('T'), KeyModifiers::ALT),
    ] {
        song_at(&mut app, 240);
        press_with(&mut app, code, modifiers);
        assert_eq!(
            speed(&app),
            240,
            "{code:?} with {modifiers:?} must not cycle the BPM"
        );
        assert!(app.undo.is_empty(), "a rejected press pushes no snapshot");
        assert!(!app.dirty, "a rejected press does not dirty the song");
    }
}

#[test]
fn unlisted_speed_follows_the_generator_tempo_rows_index_zero_fallback() {
    let (_directory, mut app, _log) = app();
    song_at(&mut app, 200);
    press(&mut app, KeyCode::Char('t'));
    assert_eq!(
        speed(&app),
        312,
        "forward from an unlisted speed reaches 92 BPM"
    );
    assert_eq!(app.status_message(), Some("BPM 92"));

    song_at(&mut app, 200);
    press_with(&mut app, KeyCode::Char('T'), KeyModifiers::SHIFT);
    assert_eq!(
        speed(&app),
        156,
        "backward from an unlisted speed reaches 184 BPM"
    );
    assert_eq!(app.status_message(), Some("BPM 184"));
}

#[test]
fn bpm_press_changes_only_the_song_default_speed() {
    let (_directory, mut app, _log) = app();
    let (inherited, explicit) = two_pattern_song(&mut app);
    let before = app.song.as_ref().unwrap().clone();

    press(&mut app, KeyCode::Char('t'));

    let song = app.song.as_ref().unwrap();
    let mut expected_generator = before.generator.clone();
    expected_generator.speed = 216;
    expected_generator.preset = None;
    assert_eq!(song.generator, expected_generator);
    assert_eq!(
        song.patterns, before.patterns,
        "no pattern steps, origins, layouts or overrides are rewritten"
    );
    assert_eq!(song.arrangement, before.arrangement);
    assert_eq!(song.playback, before.playback);

    let inherited_pattern = song.pattern(inherited).unwrap();
    assert_eq!(
        effective_timing(song, inherited_pattern, 0).0,
        216,
        "an inherited pattern follows the new song default"
    );
    let explicit_pattern = song.pattern(explicit).unwrap();
    assert_eq!(
        effective_timing(song, explicit_pattern, 0).0,
        288,
        "an explicit override keeps its own tempo"
    );
    assert_eq!(
        effective_timing(song, explicit_pattern, 3).0,
        288,
        "the explicit override still persists within its pattern"
    );
}

#[test]
fn bpm_press_is_one_undoable_dirty_edit_that_clears_the_preset() {
    let (_directory, mut app, _log) = app();
    song_at(&mut app, 240);

    press(&mut app, KeyCode::Char('t'));
    assert_eq!(speed(&app), 216);
    assert_eq!(app.undo.len(), 1, "one snapshot per press");
    assert!(app.redo.is_empty());
    assert!(app.dirty);
    assert_eq!(app.song.as_ref().unwrap().generator.preset, None);
    assert_eq!(app.status_message(), Some("BPM 133"));

    press(&mut app, KeyCode::Char('t'));
    assert_eq!(speed(&app), 192);
    assert_eq!(
        app.undo.len(),
        2,
        "the second press pushes its own snapshot"
    );
    assert_eq!(app.status_message(), Some("BPM 150"));

    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(speed(&app), 216, "undo restores the prior tempo");
    assert_eq!(app.redo.len(), 1);
    assert!(app.dirty);

    press_with(&mut app, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(speed(&app), 240);
    assert_eq!(
        app.song.as_ref().unwrap().generator.preset,
        Some(7),
        "undo restores the stored preset shortcut"
    );

    press_with(&mut app, KeyCode::Char('y'), KeyModifiers::CONTROL);
    assert_eq!(speed(&app), 216, "redo reapplies the tempo change");
    assert_eq!(app.song.as_ref().unwrap().generator.preset, None);

    press_with(&mut app, KeyCode::Char('y'), KeyModifiers::CONTROL);
    assert_eq!(speed(&app), 192);
}

#[test]
fn bpm_press_stops_song_playback_and_leaves_it_stopped() {
    let (_directory, mut app, log) = app();
    // Slot 0 inherits, so its effective tempo proves the restart compiled
    // the new song default rather than the pre-change one.
    two_pattern_song(&mut app);
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.playing, PlaybackKind::Song);
    assert!(app.is_playing());
    log.borrow_mut().clear();

    press(&mut app, KeyCode::Char('t'));
    assert_eq!(speed(&app), 216);
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(!app.is_playing(), "playback stays stopped at the new tempo");
    let calls = log.borrow().clone();
    assert!(
        calls.iter().any(|call| matches!(call, Call::Stop)),
        "{calls:?}"
    );
    assert!(
        !calls.iter().any(|call| matches!(call, Call::Play { .. })),
        "the press must not restart playback: {calls:?}"
    );
    assert_eq!(app.status_message(), Some("BPM 133"));

    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.playing, PlaybackKind::Song, "Space restarts playback");
    assert!(app.is_playing());
    assert_eq!(
        app.transport_summary(),
        ("133".to_owned(), 0, 0),
        "the restart resolves slot 0's inherited timing from the new default"
    );
}

#[test]
fn song_header_shows_the_song_default_bpm_regardless_of_slot_overrides() {
    let (_directory, mut app, _log) = app();
    let (inherited, _explicit) = two_pattern_song(&mut app);
    // Slot 0 now plays at 133 BPM while the song default stays 120 BPM.
    let slot_zero = app
        .song
        .as_mut()
        .unwrap()
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == inherited)
        .unwrap();
    slot_zero.steps[0].speed = Some(216);

    let line = header_line(&mut app);
    assert!(
        line.contains("BPM 120"),
        "header shows the song default: {line}"
    );
    assert!(
        line.contains("pattern pool  2 patterns"),
        "existing header content stays: {line}"
    );

    press(&mut app, KeyCode::Char('t'));
    let line = header_line(&mut app);
    assert!(
        line.contains("BPM 133"),
        "header follows the shortcut: {line}"
    );
}

/// Press both BPM forms and assert the song-default speed did not move.
fn assert_swallowed(app: &mut crate::ui::App) {
    let before = speed(app);
    let undo_len = app.undo.len();
    press(app, KeyCode::Char('t'));
    press_with(app, KeyCode::Char('T'), KeyModifiers::SHIFT);
    assert_eq!(speed(app), before);
    assert_eq!(
        app.undo.len(),
        undo_len,
        "a swallowed press pushes no snapshot"
    );
}

#[test]
fn bpm_shortcut_is_swallowed_by_dialog_info_help_tracker_and_generator() {
    // Dialog: deleting a referenced pattern asks for confirmation first.
    {
        let (_directory, mut app, _log) = app();
        generated(&mut app);
        app.tab = Tab::Song;
        app.song_focus = SongPane::Pool;
        press(&mut app, KeyCode::Delete);
        assert!(app.dialog.is_some(), "the delete confirmation is open");
        assert_swallowed(&mut app);
        assert!(app.dialog.is_some(), "the dialog is still open");
    }

    // Pattern info popup.
    {
        let (_directory, mut app, _log) = app();
        generated(&mut app);
        app.tab = Tab::Song;
        app.song_focus = SongPane::Pool;
        press(&mut app, KeyCode::Char('i'));
        assert!(app.song_info, "pattern info is open");
        assert_swallowed(&mut app);
        assert!(app.song_info, "pattern info is still open");
    }

    // Help overlay.
    {
        let (_directory, mut app, _log) = app();
        song_at(&mut app, 240);
        press(&mut app, KeyCode::Char('?'));
        assert!(app.help_open, "help is open");
        assert_swallowed(&mut app);
        assert!(app.help_open, "help is still open");
    }

    // Tracker overlay.
    {
        let (_directory, mut app, _log) = app();
        open_tracker(&mut app);
        assert!(app.tracker.is_some(), "the tracker is open");
        assert_swallowed(&mut app);
        assert!(app.tracker.is_some(), "the tracker is still open");
    }

    // Generator overlay.
    {
        let (_directory, mut app, _log) = app();
        song_at(&mut app, 240);
        press(&mut app, KeyCode::Char('g'));
        assert!(app.generator.is_some(), "the generator is open");
        assert_swallowed(&mut app);
        assert!(app.generator.is_some(), "the generator is still open");
    }
}
