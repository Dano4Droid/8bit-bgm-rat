//! SFX tempo editor, header/status tempo display and single-voice row tempo
//! interactions at the App shell seam.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{click, paste, press, press_with, type_text};
use crate::ui::dialog::Dialog;
use crate::ui::screen::Tab;
use crate::ui::test_support::{draw, row_text};

fn enter_sfx(app: &mut crate::ui::App) {
    app.set_tab(Tab::Sfx);
    assert!(app.sfx.is_some());
}

fn ctrl(app: &mut crate::ui::App, key: char) {
    press_with(app, KeyCode::Char(key), KeyModifiers::CONTROL);
}

fn frame(app: &mut crate::ui::App) -> String {
    let buffer = draw(app, 100, 30);
    (0..30).map(|y| row_text(&buffer, y)).collect()
}

fn type_chars(app: &mut crate::ui::App, text: &str) {
    for character in text.chars() {
        press(app, KeyCode::Char(character));
    }
}

#[test]
fn ctrl_b_tempo_editor_validates_numeric_and_commits_one_undoable_edit() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "T140 c4 T110 d4");
    assert!(frame(&mut app).contains("tempo 140"));

    ctrl(&mut app, 'b');
    match app.dialog.as_ref().expect("tempo prompt") {
        Dialog::Text { title, field, .. } => {
            assert_eq!(title, "SFX tempo");
            assert_eq!(field.value(), "140");
        }
        other => panic!("expected text prompt, got {other:?}"),
    }
    for _ in 0..3 {
        press(&mut app, KeyCode::Backspace);
    }
    type_chars(&mut app, "abc");
    press(&mut app, KeyCode::Enter);
    match app.dialog.as_ref().expect("stays open") {
        Dialog::Text { error, .. } => {
            assert!(error.as_deref().unwrap().contains("integer"), "{error:?}");
        }
        other => panic!("expected text prompt, got {other:?}"),
    }
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T140 c4 T110 d4"));

    for _ in 0..3 {
        press(&mut app, KeyCode::Backspace);
    }
    type_chars(&mut app, "90");
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_none());
    assert_eq!(app.status_message(), Some("BPM 90"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T90 c4 T110 d4"));
    assert!(
        !app.sfx.as_ref().unwrap().grid_synced(),
        "stale tempo edit keeps grid stale"
    );
    let text = frame(&mut app);
    assert!(text.contains("tempo 90"), "{text}");
    assert!(
        app.status_text().contains("BPM 90"),
        "{}",
        app.status_text()
    );

    ctrl(&mut app, 'z');
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T140 c4 T110 d4"));
    assert!(frame(&mut app).contains("tempo 140"));
    ctrl(&mut app, 'y');
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T90 c4 T110 d4"));
}

#[test]
fn tempo_editor_requires_valid_pyxel_texts_and_shows_dash_tempo() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "c4 zzz");
    let text = frame(&mut app);
    assert!(text.contains("tempo -"), "{text}");
    assert!(app.status_text().contains("BPM -"), "{}", app.status_text());

    ctrl(&mut app, 'b');
    match app.dialog.as_ref().expect("tempo prompt") {
        Dialog::Text { field, .. } => assert_eq!(field.value(), ""),
        other => panic!("expected text prompt, got {other:?}"),
    }
    type_text(&mut app, "100");
    match app.dialog.as_ref().expect("stays open on invalid texts") {
        Dialog::Text { error, .. } => {
            let message = error.as_deref().expect("inline error");
            assert!(message.contains("MML:"), "{message}");
        }
        other => panic!("expected text prompt, got {other:?}"),
    }
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("c4 zzz"));
    press(&mut app, KeyCode::Esc);
    assert!(app.dialog.is_none());
}

#[test]
fn header_and_status_show_mixed_and_row_specific_tempo() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "T140 c4");
    press(&mut app, KeyCode::F(7));
    paste(&mut app, "d4");
    let text = frame(&mut app);
    assert!(text.contains("tempo mixed"), "{text}");
    assert!(
        app.status_text().contains("BPM mixed"),
        "{}",
        app.status_text()
    );
    ctrl(&mut app, 'g');
    assert!(
        app.status_message().unwrap().contains("tempo"),
        "{:?}",
        app.status_message()
    );
    assert!(!app.sfx.as_ref().unwrap().grid_synced());

    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "c4 d4");
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Enter);
    paste(&mut app, "T90 V50");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.sfx.as_ref().unwrap().grid_command(0, 0), Some("V50"));
    assert_eq!(app.sfx.as_ref().unwrap().grid_tempo_at(0, 0), Some(90));
    let text = frame(&mut app);
    assert!(text.contains("tempo 90"), "{text}");
    assert!(
        app.status_text().contains("BPM 90"),
        "{}",
        app.status_text()
    );

    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    paste(&mut app, "T180");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.sfx.as_ref().unwrap().grid_command(0, 1), Some("T180"));
    let text = frame(&mut app);
    assert!(
        text.contains("tempo 90"),
        "shared start tempo stays: {text}"
    );
    assert!(
        app.status_text().contains("BPM 180"),
        "{}",
        app.status_text()
    );
    press(&mut app, KeyCode::Up);
    assert!(
        app.status_text().contains("BPM 90"),
        "{}",
        app.status_text()
    );
}

#[test]
fn header_click_opens_tempo_editor_digit_paste_and_add_voice_keeps_tempo() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    let _ = frame(&mut app);
    click(&mut app, 5, 2);
    match app
        .dialog
        .as_ref()
        .expect("header click opened tempo prompt")
    {
        Dialog::Text { title, field, .. } => {
            assert_eq!(title, "SFX tempo");
            assert_eq!(field.value(), "120");
        }
        other => panic!("expected text prompt, got {other:?}"),
    }
    for _ in 0..3 {
        press(&mut app, KeyCode::Backspace);
    }
    paste(&mut app, "x1y5z0");
    match app.dialog.as_ref().unwrap() {
        Dialog::Text { field, .. } => assert_eq!(field.value(), "150"),
        _ => unreachable!(),
    }
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_none());
    assert_eq!(app.status_message(), Some("BPM 150"));
    assert_eq!(app.sfx.as_ref().unwrap().voice(0), Some("T150"));
    let text = frame(&mut app);
    assert!(text.contains("tempo 150"), "{text}");

    press(&mut app, KeyCode::F(7));
    assert_eq!(app.sfx.as_ref().unwrap().voice_count(), 2);
    let text = frame(&mut app);
    assert!(text.contains("tempo 150"), "{text}");
    assert!(!text.contains("tempo mixed"), "{text}");
    assert!(
        app.status_text().contains("BPM 150"),
        "{}",
        app.status_text()
    );
}
