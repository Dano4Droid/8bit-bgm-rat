//! SFX playback, loop, audition, strip integration and stop triggers at the App seam.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use ratatui::style::Color;

use super::{app_with_mml, click, paste, press, press_with, retype, select_file_row, type_text};
use crate::model::step::Lane;
use crate::sfx::SfxService;
use crate::ui::files::FileKind;
use crate::ui::screen::Tab;
use crate::ui::sfx::SfxFocus;
use crate::ui::strip::STRIP_WIDTH;
use crate::ui::test_support::{Call, draw, row_text};

fn enter(app: &mut crate::ui::App) {
    super::enter_sfx(app);
}

fn ctrl(app: &mut crate::ui::App, key: char) {
    press_with(app, KeyCode::Char(key), KeyModifiers::CONTROL);
}

fn save_sfx(directory: &std::path::Path, name: &str, text: &str) {
    let mut service = SfxService::new(directory);
    service.set_voice_text(0, text.to_owned()).unwrap();
    service.save_as(name, true).unwrap();
}

fn synced_playing(app: &mut crate::ui::App) {
    enter(app);
    paste(app, "c4 d4");
    ctrl(app, 'g');
    press(app, KeyCode::F(5));
    assert!(app.audio.mml_active(), "synced playback started");
}

#[test]
fn synced_f5_and_enter_start_at_cursor_offset_report_rows_and_stop() {
    let (_dir, mut app, log, handle) = app_with_mml();
    enter(&mut app);
    paste(&mut app, "c4 d4");
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Down);
    let expected_start = app.sfx.as_ref().unwrap().row_to_seconds(1).unwrap();
    let expected_total = app
        .sfx
        .as_ref()
        .unwrap()
        .timing_plan()
        .unwrap()
        .total_seconds();
    log.borrow_mut().clear();

    press(&mut app, KeyCode::F(5));
    assert_eq!(
        log.borrow().as_slice(),
        &[
            Call::StopPreview,
            Call::MmlSynced {
                voices: vec!["T120 C4 D4".to_owned()],
                start_secs: expected_start,
                total_secs: expected_total,
                looped: false,
            }
        ]
    );
    assert_eq!(handle.borrow().as_ref().copied(), Some(expected_start));
    assert!(
        app.status_text().contains("playing"),
        "{}",
        app.status_text()
    );
    assert!(
        app.status_text().contains("row 1/2"),
        "{}",
        app.status_text()
    );
    draw(&mut app, 100, 30);

    press(&mut app, KeyCode::Home);
    *handle.borrow_mut() = Some(expected_start + 0.1);
    let buffer = draw(&mut app, 100, 30);
    let status = row_text(&buffer, 0);
    assert!(status.contains("playing"), "{status}");
    assert!(status.contains("row 1/2"), "{status}");
    // The playback row carries the tracker-style reversed highlight.
    let row_one = (0..30)
        .find(|y| row_text(&buffer, *y).contains("| C4"))
        .expect("row 1 rendered");
    assert!(
        (1..100).any(|x| buffer[(x, row_one)]
            .modifier
            .contains(ratatui::style::Modifier::REVERSED)),
        "playback row is highlighted even away from the cursor"
    );

    log.borrow_mut().clear();
    press(&mut app, KeyCode::F(5));
    assert!(log.borrow().contains(&Call::Stop));
    assert!(!app.audio.mml_active());
    assert_eq!(app.sfx_playback_row(), None);
    let status = app.status_text();
    assert!(status.contains("stopped"), "{status}");

    // Enter on a note cell toggles play; the command cell keeps opening its editor.
    press(&mut app, KeyCode::Home);
    log.borrow_mut().clear();
    press(&mut app, KeyCode::Enter);
    assert!(
        log.borrow()
            .iter()
            .any(|call| matches!(call, Call::MmlSynced { .. }))
    );
    press(&mut app, KeyCode::Enter);
    assert!(!app.audio.mml_active());
}

#[test]
fn synced_loop_toggle_uses_set_looped_wraps_rows_and_new_resets_it() {
    let (_dir, mut app, log, handle) = app_with_mml();
    enter(&mut app);
    paste(&mut app, "c4 d4");
    ctrl(&mut app, 'g');
    log.borrow_mut().clear();
    press(&mut app, KeyCode::F(6));
    assert!(app.sfx_ui.loop_enabled);
    assert!(
        log.borrow().is_empty(),
        "toggle without playback calls nothing"
    );

    press(&mut app, KeyCode::F(5));
    let total = match log.borrow().last().expect("synced play") {
        Call::MmlSynced {
            total_secs, looped, ..
        } => {
            assert!(*looped);
            *total_secs
        }
        other => panic!("expected synced play, got {other:?}"),
    };
    // A wrapped elapsed value maps back to row 0 with the loop flag.
    *handle.borrow_mut() = Some(total + 0.1);
    let buffer = draw(&mut app, 100, 30);
    assert!(row_text(&buffer, 0).contains("row 0/2"));

    log.borrow_mut().clear();
    press(&mut app, KeyCode::F(6));
    assert!(!app.sfx_ui.loop_enabled);
    assert_eq!(log.borrow().as_slice(), &[Call::SetLooped(false)]);
    press(&mut app, KeyCode::F(6));
    assert_eq!(
        log.borrow().as_slice(),
        &[Call::SetLooped(false), Call::SetLooped(true)]
    );

    app.new_sfx();
    assert!(!app.sfx_ui.loop_enabled, "new resets loop");
}

#[test]
fn stale_text_play_refuses_invalid_or_noteless_and_raw_f6_restarts_from_zero() {
    let (_dir, mut app, log, _handle) = app_with_mml();
    enter(&mut app);
    paste(&mut app, "c4 d4");
    log.borrow_mut().clear();
    press(&mut app, KeyCode::F(5));
    let (total, voices) = match log.borrow().last().expect("raw play") {
        Call::MmlRaw {
            voices,
            total_secs,
            looped,
        } => {
            assert!(!*looped);
            assert_eq!(voices, &vec!["c4 d4".to_owned()]);
            (total_secs.expect("finite raw total"), voices.clone())
        }
        other => panic!("expected raw play, got {other:?}"),
    };
    assert!(total > 0.0);
    assert!(app.audio.mml_active());
    let status = app.status_text();
    assert!(
        status.contains("playing") && status.contains("stale"),
        "{status}"
    );
    assert!(
        !status.contains("row "),
        "stale suppresses row totals: {status}"
    );
    assert_eq!(app.sfx_playback_row(), None);
    let _ = draw(&mut app, 100, 30);
    assert!(
        app.markers.encodings().is_empty(),
        "no strip markers in text mode"
    );

    // F6 mid-playback stops and restarts raw voices from the start with the new flag.
    log.borrow_mut().clear();
    press(&mut app, KeyCode::F(6));
    assert!(app.sfx_ui.loop_enabled);
    assert_eq!(
        log.borrow().iter().take(2).collect::<Vec<_>>(),
        [&Call::StopPreview, &Call::Stop]
    );
    assert!(matches!(
        log.borrow().last(),
        Some(Call::MmlRaw {
            voices: v,
            total_secs: Some(t),
            looped: true,
        }) if *v == voices && (*t - total).abs() < 1e-9
    ));
    assert!(app.audio.mml_active(), "restarted raw playback is active");

    // Infinite repeats stay active regardless of the loop flag.
    let (_dir, mut app, log, _handle) = app_with_mml();
    enter(&mut app);
    paste(&mut app, "[c4]0");
    log.borrow_mut().clear();
    press(&mut app, KeyCode::F(5));
    assert!(matches!(
        log.borrow().last(),
        Some(Call::MmlRaw {
            total_secs: None,
            looped: false,
            ..
        })
    ));
    log.borrow_mut().clear();
    press(&mut app, KeyCode::F(6));
    assert!(matches!(
        log.borrow().last(),
        Some(Call::MmlRaw {
            total_secs: None,
            looped: true,
            ..
        })
    ));
    assert!(app.audio.mml_active());

    // Invalid text names the Pyxel error and makes no audio call.
    let (_dir, mut app, log, _handle) = app_with_mml();
    enter(&mut app);
    paste(&mut app, "c4 zzz");
    log.borrow_mut().clear();
    press(&mut app, KeyCode::F(5));
    assert!(
        app.status_message().unwrap().contains("MML:"),
        "{:?}",
        app.status_message()
    );
    assert!(log.borrow().is_empty());

    // Empty/rest/state-only documents refuse `nothing to play` with no audio call.
    for text in ["", "r4", "V50 @2"] {
        let (_dir, mut app, log, _handle) = app_with_mml();
        enter(&mut app);
        if !text.is_empty() {
            paste(&mut app, text);
        }
        log.borrow_mut().clear();
        press(&mut app, KeyCode::F(5));
        assert_eq!(app.status_message(), Some("nothing to play"), "{text:?}");
        assert!(log.borrow().is_empty(), "no audio call for {text:?}");
    }
}

#[test]
fn strip_clicks_and_grid_note_entry_audition_through_sfx_tones() {
    let (_dir, mut app, log, _handle) = app_with_mml();
    enter(&mut app);
    paste(&mut app, "@3 c4 @5 d4");
    ctrl(&mut app, 'g');
    log.borrow_mut().clear();
    let _ = draw(&mut app, 100, 30);
    click(&mut app, 2, 28);
    assert_eq!(
        log.borrow().as_slice(),
        &[Call::SfxAudition { pitch: 12, tone: 3 }]
    );

    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Down);
    log.borrow_mut().clear();
    let _ = draw(&mut app, 100, 30);
    click(&mut app, 2, 28);
    assert_eq!(
        log.borrow().as_slice(),
        &[Call::SfxAudition { pitch: 12, tone: 5 }]
    );

    log.borrow_mut().clear();
    press(&mut app, KeyCode::Char('c'));
    assert_eq!(
        log.borrow().as_slice(),
        &[Call::SfxAudition { pitch: 60, tone: 5 }],
        "grid note entry auditions its written pitch at the row's @"
    );

    // Stale text uses the last @ before the first Note; note-less/invalid use 0.
    for (text, tone) in [("@7 @2 c4 @9 d4", 2), ("V50 @4", 0), ("c4 zzz", 0)] {
        let (_dir, mut app, log, _handle) = app_with_mml();
        enter(&mut app);
        paste(&mut app, text);
        let _ = draw(&mut app, 100, 30);
        log.borrow_mut().clear();
        click(&mut app, 2, 28);
        assert_eq!(
            log.borrow().as_slice(),
            &[Call::SfxAudition { pitch: 12, tone }],
            "{text:?}"
        );
    }
}

#[test]
fn sfx_strip_octave_arrows_shift_o_minus1_o9_and_hide_band_outside_0_4() {
    let (_dir, mut app, _log, _handle) = app_with_mml();
    enter(&mut app);
    let lit = Color::Rgb(52, 52, 66);
    let neutral = Color::Rgb(28, 28, 34);
    let band_x = 2 + 4 * 7 * 2; // O4 C key
    let mut buffer = draw(&mut app, 100, 30);
    assert_eq!(buffer[(band_x, 28)].bg, lit, "O4 band highlighted");

    for _ in 0..8 {
        click(&mut app, STRIP_WIDTH - 1, 28);
    }
    assert_eq!(app.sfx_ui.entry_octave, 9, "clamped at O9");
    assert!(row_text(&draw(&mut app, 100, 30), 2).contains("oct 9"));
    buffer = draw(&mut app, 100, 30);
    assert_eq!(buffer[(band_x, 28)].bg, neutral, "O9 hides input band");

    for _ in 0..12 {
        click(&mut app, 0, 28);
    }
    assert_eq!(app.sfx_ui.entry_octave, -1, "clamped at O-1");
    assert!(row_text(&draw(&mut app, 100, 30), 2).contains("oct -1"));
    buffer = draw(&mut app, 100, 30);
    assert_eq!(buffer[(band_x, 28)].bg, neutral, "O-1 hides input band");

    for _ in 0..5 {
        click(&mut app, STRIP_WIDTH - 1, 28);
    }
    assert_eq!(app.sfx_ui.entry_octave, 4);
    buffer = draw(&mut app, 100, 30);
    assert_eq!(buffer[(band_x, 28)].bg, lit, "O4 lifts the band again");
}

#[test]
fn strip_markers_map_voices_to_slots_for_sounding_pitches_and_clear_on_stop() {
    let (_dir, mut app, _log, handle) = app_with_mml();
    enter(&mut app);
    paste(&mut app, "c4");
    press(&mut app, KeyCode::F(7));
    paste(&mut app, "O0 c4");
    press(&mut app, KeyCode::F(7));
    paste(&mut app, "O9 B#");
    press(&mut app, KeyCode::F(7));
    paste(&mut app, "V50");
    ctrl(&mut app, 'g');
    assert!(app.sfx.as_ref().unwrap().grid_synced());
    press(&mut app, KeyCode::F(5));
    *handle.borrow_mut() = Some(0.0);
    let _ = draw(&mut app, 100, 30);
    assert_eq!(
        app.markers.encodings(),
        vec![(Lane::Melody, 48), (Lane::Bass, 0)],
        "voice 0/1 map to slots 0/1; out-of-range/empty voices omitted"
    );

    assert!(app.animating());
    *handle.borrow_mut() = None;
    let _ = draw(&mut app, 100, 30);
    assert!(app.markers.encodings().is_empty(), "markers clear on stop");
    assert!(app.step_view.is_none());
    assert!(app.status_text().contains("stopped"));
    assert!(
        !app.animating(),
        "the final redraw clears playback activity"
    );

    // Stale/text playback suppresses strip markers entirely.
    let (_dir, mut app, _log, _handle) = app_with_mml();
    enter(&mut app);
    paste(&mut app, "c4");
    press(&mut app, KeyCode::F(5));
    let _ = draw(&mut app, 100, 30);
    assert!(app.markers.encodings().is_empty());
}

#[test]
fn playback_stops_on_edits_history_and_convert_while_save_keeps_playing() {
    // Text edit stops.
    let (_dir, mut app, _log, _handle) = app_with_mml();
    synced_playing(&mut app);
    press(&mut app, KeyCode::Char('x'));
    assert!(!app.audio.mml_active());

    // Grid edit stops.
    let (_dir, mut app, _log, _handle) = app_with_mml();
    synced_playing(&mut app);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.sfx_ui.focus, SfxFocus::Grid);
    press(&mut app, KeyCode::Char('r'));
    assert!(!app.audio.mml_active());

    // Undo and redo stop.
    let (_dir, mut app, _log, _handle) = app_with_mml();
    enter(&mut app);
    paste(&mut app, "c4");
    paste(&mut app, " d4");
    press(&mut app, KeyCode::F(5));
    assert!(app.audio.mml_active());
    ctrl(&mut app, 'z');
    assert!(!app.audio.mml_active());
    press(&mut app, KeyCode::F(5));
    assert!(app.audio.mml_active());
    ctrl(&mut app, 'y');
    assert!(!app.audio.mml_active());

    // Save and Save As leave playback running.
    let (dir, mut app, log, _handle) = app_with_mml();
    synced_playing(&mut app);
    log.borrow_mut().clear();
    ctrl(&mut app, 's');
    type_text(&mut app, "Keep");
    assert!(app.dialog.is_none());
    assert!(app.audio.mml_active(), "Save leaves playing");
    ctrl(&mut app, 's');
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Keep"));
    assert!(app.audio.mml_active(), "bound Save leaves playing");
    press_with(
        &mut app,
        KeyCode::Char('S'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    retype(&mut app, "KeepTwo");
    assert!(app.audio.mml_active(), "Save As leaves playing");
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("KeepTwo"));
    assert!(!log.borrow().iter().any(|call| matches!(call, Call::Stop)));

    // Convert to grid invocation stops even when it refuses.
    let (_dir, mut app, _log, _handle) = app_with_mml();
    enter(&mut app);
    paste(&mut app, "[c4]0");
    press(&mut app, KeyCode::F(5));
    assert!(app.audio.mml_active());
    ctrl(&mut app, 'g');
    assert!(!app.audio.mml_active());
    assert!(app.status_message().is_some());
    assert!(!app.sfx.as_ref().unwrap().grid_synced());
    let _ = dir;
}

#[test]
fn playback_stops_on_new_open_close_quit_rename_and_active_delete() {
    let (dir, mut app, _log, _handle) = app_with_mml();
    save_sfx(dir.path(), "Saved", "c4");
    synced_playing(&mut app);
    ctrl(&mut app, 'n');
    assert!(!app.audio.mml_active(), "new invocation stops before guard");
    assert!(app.dialog.is_some());
    press(&mut app, KeyCode::Esc);

    let (_dir, mut app, _log, _handle) = app_with_mml();
    synced_playing(&mut app);
    ctrl(&mut app, 'w');
    assert!(!app.audio.mml_active(), "close stops before guard");
    assert!(app.dialog.is_some());
    press(&mut app, KeyCode::Esc);

    let (_dir, mut app, _log, _handle) = app_with_mml();
    synced_playing(&mut app);
    ctrl(&mut app, 'q');
    assert!(!app.audio.mml_active(), "quit stops before guard");
    assert!(app.dialog.is_some());
    press(&mut app, KeyCode::Esc);

    // Open/load stops playback.
    let (dir, mut app, _log, _handle) = app_with_mml();
    save_sfx(dir.path(), "Loaded", "c4");
    enter(&mut app);
    app.set_tab(Tab::Files);
    select_file_row(&mut app, FileKind::Sfx, "Loaded");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.sfx.as_ref().unwrap().filename(), Some("Loaded"));
    press(&mut app, KeyCode::F(5));
    assert!(app.audio.mml_active());
    app.set_tab(Tab::Files);
    select_file_row(&mut app, FileKind::Sfx, "Loaded");
    press(&mut app, KeyCode::Enter);
    assert!(!app.audio.mml_active());

    // Active rename stops at invocation.
    let (dir, mut app, _log, _handle) = app_with_mml();
    save_sfx(dir.path(), "Active", "c4");
    enter(&mut app);
    app.set_tab(Tab::Files);
    select_file_row(&mut app, FileKind::Sfx, "Active");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::F(5));
    assert!(app.audio.mml_active());
    press(&mut app, KeyCode::F(2));
    assert!(!app.audio.mml_active(), "active rename stops");
    press(&mut app, KeyCode::Esc);

    // Active delete stops at invocation.
    press(&mut app, KeyCode::F(5));
    assert!(app.audio.mml_active());
    app.set_tab(Tab::Files);
    select_file_row(&mut app, FileKind::Sfx, "Active");
    press(&mut app, KeyCode::Delete);
    assert!(!app.audio.mml_active(), "active delete stops");
    press(&mut app, KeyCode::Esc);
}

#[test]
fn sfx_status_hints_and_stale_tempo_are_described_honestly() {
    let (_dir, mut app, _log, _handle) = app_with_mml();
    enter(&mut app);
    let _ = draw(&mut app, 120, 30);
    let text = app.status_text();
    assert!(text.contains("untitled"), "{text}");
    assert!(text.contains("stopped"), "{text}");
    assert!(text.contains("row 0/0"), "{text}");
    let buffer = draw(&mut app, 120, 30);
    let hints = row_text(&buffer, 29);
    for expected in [
        "F5 play",
        "F6 loop",
        "Ctrl+G convert",
        "octave",
        "close",
        "? types",
    ] {
        assert!(hints.contains(expected), "hints show {expected:?}: {hints}");
    }

    paste(&mut app, "T140 c4");
    press(&mut app, KeyCode::F(7));
    paste(&mut app, "d4");
    let status = app.status_text();
    assert!(status.contains("BPM mixed"), "{status}");
    assert!(status.contains("stale"), "{status}");
    assert!(status.contains("stopped"), "{status}");
    assert!(!status.contains("row "), "{status}");
    press(&mut app, KeyCode::F(5));
    let status = app.status_text();
    assert!(status.contains("playing"), "{status}");
    assert!(status.contains("BPM mixed"), "{status}");
    assert!(status.contains("stale"), "{status}");
    assert!(!status.contains("row "), "{status}");

    let (_dir, mut app, _log, _handle) = app_with_mml();
    enter(&mut app);
    paste(&mut app, "c4 d4");
    ctrl(&mut app, 'g');
    assert!(
        app.status_text().contains("row 0/2"),
        "{}",
        app.status_text()
    );
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Down);
    assert!(
        app.status_text().contains("row 1/2"),
        "{}",
        app.status_text()
    );
}
