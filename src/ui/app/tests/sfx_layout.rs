//! SFX tab layout at common terminal sizes: header, text wrapping, four-voice
//! grid fit, overlays, hints, status messages and playhead highlight.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app_with_mml, paste, press, press_with};
use crate::sfx::SfxService;
use crate::ui::test_support::{draw, row_text};

fn enter_sfx(app: &mut crate::ui::App) {
    app.set_tab(crate::ui::screen::Tab::Sfx);
    assert!(app.sfx.is_some());
}

fn ctrl(app: &mut crate::ui::App, key: char) {
    press_with(app, KeyCode::Char(key), KeyModifiers::CONTROL);
}

fn frame_text(app: &mut crate::ui::App, width: u16, height: u16) -> String {
    let buffer = draw(app, width, height);
    (0..height).map(|y| row_text(&buffer, y)).collect()
}

#[test]
fn narrow_80_columns_keep_header_hints_and_mode_lock_message_visible() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    let _ = draw(&mut app, 80, 30);
    let buffer = draw(&mut app, 80, 30);
    let header = format!("{}{}", row_text(&buffer, 2), row_text(&buffer, 3));
    for needle in [
        "SFX",
        "untitled",
        "voice 1/1",
        "valid",
        "focus text",
        "tempo 120",
        "res 1/16",
        "oct 4",
        "loop off",
    ] {
        assert!(
            header.contains(needle),
            "80-col header shows {needle:?}: {header}"
        );
    }
    assert!(
        !row_text(&buffer, 2).contains("loop off"),
        "narrow header splits into two lines"
    );

    let hints = row_text(&buffer, 29);
    for needle in [
        "F5 play",
        "F6 loop",
        "Ctrl+G convert",
        "Enter cell",
        "octave",
        "Ctrl+W close",
        "? help",
    ] {
        assert!(
            hints.contains(needle),
            "80-col hints show {needle:?}: {hints}"
        );
    }
    assert_eq!(hints.chars().count(), 80, "80-col hint row fits exactly");
    assert!(hints.trim_end().ends_with("? help"), "{hints}");

    // Mode-lock message sits at the transient tail and stays visible at 80.
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Char('['));
    let buffer = draw(&mut app, 80, 30);
    let status = row_text(&buffer, 0);
    assert!(
        status.ends_with(" | Close SFX to return to music"),
        "{status}"
    );
    assert!(
        status.contains('…'),
        "prefix elided at 80 columns: {status}"
    );

    // 100 columns: one-line header and the full hint form.
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    let buffer = draw(&mut app, 100, 30);
    let header = row_text(&buffer, 2);
    for needle in [
        "SFX",
        "untitled",
        "voice 1/1",
        "valid",
        "focus text",
        "tempo 120",
        "res 1/16",
        "oct 4",
        "loop off",
    ] {
        assert!(
            header.contains(needle),
            "100-col header shows {needle:?}: {header}"
        );
    }
    let hints = row_text(&buffer, 29);
    assert!(hints.contains("Tab focus"), "{hints}");
    assert!(hints.contains("Ctrl+S save"), "{hints}");
    assert!(hints.trim_end().ends_with("? help"), "{hints}");

    // 120x40: wide header, full hint row and the strip all fit cleanly.
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    let buffer = draw(&mut app, 120, 40);
    let status = row_text(&buffer, 0);
    assert!(
        status.contains("8bit BGM rat") && status.contains("SFX 1/1 valid"),
        "{status}"
    );
    let header = row_text(&buffer, 2);
    for needle in [
        "voice 1/1",
        "focus text",
        "tempo 120",
        "res 1/16",
        "oct 4",
        "loop off",
    ] {
        assert!(
            header.contains(needle),
            "120-col header shows {needle:?}: {header}"
        );
    }
    let hints = row_text(&buffer, 39);
    assert!(
        hints.contains("Tab focus") && hints.contains("Ctrl+S save"),
        "{hints}"
    );
    assert!(hints.trim_end().ends_with("? help"), "{hints}");
}

#[test]
fn four_voice_grid_fits_80_and_100_columns_without_horizontal_clipping() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    paste(&mut app, "@ENV1{127,10,64} c4 d4");
    press(&mut app, KeyCode::F(7));
    paste(&mut app, "e4");
    press(&mut app, KeyCode::F(7));
    paste(&mut app, "f4");
    press(&mut app, KeyCode::F(7));
    paste(&mut app, "g4");
    ctrl(&mut app, 'g');

    for width in [80u16, 100, 120] {
        let buffer = draw(&mut app, width, 30);
        let text: String = (0..30).map(|y| row_text(&buffer, y)).collect();
        let heading = (0..30)
            .map(|y| row_text(&buffer, y))
            .find(|row| row.contains("v4C"))
            .unwrap_or_else(|| panic!("{width}: v4C heading visible: {text}"));
        for needle in ["row", "v1N", "v1C", "v2N", "v3N", "v4N", "v4C"] {
            assert!(
                heading.contains(needle),
                "{width}: heading has {needle:?}: {heading}"
            );
        }
        assert!(
            heading.trim_end().chars().count() <= usize::from(width),
            "{width}: heading fits: {heading}"
        );
        assert!(
            text.contains('…'),
            "{width}: long command is ellipsized, not clipped"
        );
        assert!(
            text.contains("C4") && text.contains("G4"),
            "{width}: notes visible"
        );
    }
}

#[test]
fn wrapped_text_scrolls_with_the_cursor_at_80_24() {
    let (_directory, mut app, _log) = super::app();
    enter_sfx(&mut app);
    let notes = "c4 ".repeat(28);
    let text = format!("{notes}AA\n{notes}BB\n{notes}CC\n{notes}DD");
    paste(&mut app, &text);
    let frame = frame_text(&mut app, 80, 24);
    assert!(
        frame.contains("DD"),
        "tail of the cursor line is visible: {frame}"
    );
    assert!(
        !frame.contains("AA"),
        "the view scrolled past the first wrapped logical line: {frame}"
    );
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Up);
    let frame = frame_text(&mut app, 80, 24);
    assert!(
        frame.contains("AA"),
        "moving up scrolls the wrapped rows back: {frame}"
    );
}

#[test]
fn command_overlay_and_picker_fit_and_scroll_at_80_columns() {
    let (directory, mut app, _log) = super::app();
    let long_name = "very-long-sound-effect-name-that-needs-ellipsis-in-the-picker-overlay";
    let mut service = SfxService::new(directory.path());
    service.set_voice_text(0, "c4".into()).unwrap();
    service.save_as(long_name, true).unwrap();

    enter_sfx(&mut app);
    ctrl(&mut app, 'o');
    let buffer = draw(&mut app, 80, 24);
    let frame: String = (0..24).map(|y| row_text(&buffer, y)).collect();
    assert!(frame.contains("Open SFX"), "{frame}");
    assert!(frame.contains("Esc cancel"), "{frame}");
    assert!(
        frame.contains('…'),
        "long picker name is ellipsized: {frame}"
    );
    assert!(frame.contains("very-long-sound"), "{frame}");
    press(&mut app, KeyCode::Esc);

    paste(&mut app, "c4 d4");
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Enter);
    paste(
        &mut app,
        "@ENV1{127,10,64,20,30,40,50,60,70} @VIB1{24,12,100} @GLI1{*,*} K-2 Y25 @2 V90",
    );
    let frame = frame_text(&mut app, 80, 24);
    assert!(frame.contains("Command voice 1 row 0"), "{frame}");
    assert!(frame.contains("Enter commit  Esc cancel"), "{frame}");
    assert!(
        frame.contains("V90"),
        "wrapped command tail visible: {frame}"
    );
    press(&mut app, KeyCode::Esc);
}

#[test]
fn playhead_row_highlight_and_status_stay_aligned_at_80_columns() {
    let (_dir, mut app, _log, _handle) = app_with_mml();
    enter_sfx(&mut app);
    let notes = "c4 ".repeat(20);
    paste(&mut app, &notes);
    ctrl(&mut app, 'g');
    press(&mut app, KeyCode::Tab);
    for _ in 0..15 {
        press(&mut app, KeyCode::Down);
    }
    press(&mut app, KeyCode::F(5));
    press(&mut app, KeyCode::Down);
    let buffer = draw(&mut app, 80, 30);
    let status = row_text(&buffer, 0);
    assert!(status.contains("playing"), "{status}");
    assert!(status.contains("row 15/20"), "{status}");
    assert!(status.contains("BPM 120"), "{status}");
    let row = (0..30)
        .find(|y| row_text(&buffer, *y).contains(" 15 |"))
        .expect("row 15 rendered");
    assert!(
        (1..80).any(|x| buffer[(x, row)]
            .modifier
            .contains(ratatui::style::Modifier::REVERSED)),
        "playhead row highlighted at 80 columns: {}",
        row_text(&buffer, row)
    );
    press(&mut app, KeyCode::F(5));
    assert!(!app.audio.mml_active());
}
