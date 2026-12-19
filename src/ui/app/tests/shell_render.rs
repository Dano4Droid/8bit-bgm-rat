//! Seam 1: the whole shell renders the same chrome on every registry screen.

use ratatui::style::Modifier;

use super::{app, click, press};
use crate::ui::screen::{SCREENS, Screen, Tab};
use crate::ui::strip::KEY_BAND_WIDTH;
use crate::ui::test_support::{draw, row_text};

fn stage_screen(app: &mut crate::ui::App, screen: Screen) {
    app.help_open = screen == Screen::Help;
    match screen {
        Screen::Tracker => {
            app.new_song();
            app.new_empty_pattern();
            let id = app.selected_pool().expect("pattern");
            crate::ui::tracker::open(app, id, None);
        }
        Screen::Generator => {
            app.new_song();
            crate::ui::generator::open(app, crate::ui::generator::GeneratorTarget::Song);
            assert!(app.generator.is_some(), "the overlay opened");
        }
        Screen::Regeneration => {
            app.new_song();
            app.new_empty_pattern();
            let id = app.selected_pool().expect("pattern");
            crate::ui::regeneration::open_pattern(app, id);
            assert!(app.regeneration.is_some(), "the overlay opened");
        }
        Screen::Sfx => super::enter_sfx(app),
        _ => {}
    }
    if let Some(tab) = screen.tab() {
        app.tab = tab;
    } else {
        app.tab = Tab::Song;
    }
}

#[test]
fn every_registry_screen_draws_the_strip_above_the_hints() {
    for entry in SCREENS {
        let (_directory, mut app, _log) = app();
        stage_screen(&mut app, entry.screen);
        let buffer = draw(&mut app, 100, 30);

        let hints = row_text(&buffer, 29);
        if entry.screen == Screen::Files {
            assert!(hints.contains("N new SFX"), "{}: {hints}", entry.title);
            assert!(hints.contains("F5 refresh"), "{}: {hints}", entry.title);
        } else {
            assert!(hints.contains("octave"), "{}: {hints}", entry.title);
        }
        let white = row_text(&buffer, 28);
        assert_eq!(&white[..2], "<<", "{}: {white}", entry.title);
        assert_eq!(white.chars().count(), 100);
        assert_eq!(white.matches('<').count(), 2, "{}", entry.title);
        assert_eq!(white.matches('>').count(), 2, "{}", entry.title);
        assert_eq!(white.chars().nth(2), Some('C'), "{}", entry.title);

        let bar = row_text(&buffer, 26);
        assert!(
            bar.contains('▄') || bar.contains('▀'),
            "{}: range bars render on every screen: {bar}",
            entry.title
        );
    }
}

#[test]
fn exactly_one_strip_is_drawn_on_every_screen() {
    for entry in SCREENS {
        let (_directory, mut app, _log) = app();
        stage_screen(&mut app, entry.screen);
        let buffer = draw(&mut app, 120, 30);
        for row in [26u16, 27, 28] {
            let text = row_text(&buffer, row);
            assert_eq!(
                text.chars().filter(|c| *c == '<').count(),
                2,
                "{} row {row}: {text}",
                entry.title
            );
        }
        // The band is 70 cells between the arrows and never repeats.
        let sharp = row_text(&buffer, 27);
        assert_eq!(sharp.chars().nth(3), Some('#'));
        assert_eq!(sharp.chars().nth(2 + KEY_BAND_WIDTH as usize), Some('>'));
    }
}

#[test]
fn twenty_eight_rows_drop_the_drum_abbreviations_but_keep_the_bars() {
    let (_directory, mut app, _log) = app();
    let full = draw(&mut app, 100, 30);
    let bar30 = row_text(&full, 26);
    let tail30: String = bar30.chars().skip(74).collect();
    assert!(tail30.contains("BD"), "drum labels at 30 rows: {bar30}");

    let short = draw(&mut app, 100, 28);
    let bar28 = row_text(&short, 25);
    let tail28: String = bar28.chars().skip(74).collect();
    assert!(!tail28.contains("BD"), "no drum labels at 28 rows: {bar28}");
    assert!(
        bar28.contains('▄') || bar28.contains('▀'),
        "range bars survive at 28 rows: {bar28}"
    );
    let hints = row_text(&short, 27);
    assert!(!hints.contains("octave"), "hints are gone: {hints}");
}

#[test]
fn the_status_line_shows_name_file_dirty_marker_transport_and_audio() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    assert!(app.save_to("Status", None));
    app.mark_edited();
    let buffer = draw(&mut app, 120, 30);
    let status = row_text(&buffer, 0);
    assert!(status.contains("8bit BGM rat"), "{status}");
    assert!(status.contains("Status.bgmrat"), "{status}");
    assert!(status.contains('*'), "dirty marker: {status}");
    assert!(status.contains("BPM"), "{status}");
    assert!(status.contains("slot 0"), "{status}");
    assert!(status.contains("step 0"), "{status}");
    assert!(status.contains("audio ready"), "{status}");
}

#[test]
fn an_unavailable_audio_backend_is_named_on_the_status_line() {
    use crate::audio::AudioState;
    use crate::ui::test_support::RecordingAudio;

    let directory = tempfile::tempdir().unwrap();
    let (audio, _log) = RecordingAudio::with_state(AudioState::Unavailable);
    let mut app = crate::ui::App::new(Box::new(audio), directory.path());
    let buffer = draw(&mut app, 100, 30);
    assert!(row_text(&buffer, 0).contains("audio unavailable"));

    let (audio, _log) = RecordingAudio::with_state(AudioState::Failed("device lost".into()));
    let mut app = crate::ui::App::new(Box::new(audio), directory.path());
    let buffer = draw(&mut app, 100, 30);
    assert!(row_text(&buffer, 0).contains("audio error: device lost"));
}

#[test]
fn the_tab_row_lists_all_tabs_and_highlight_moves() {
    let (_directory, mut app, _log) = app();
    let buffer = draw(&mut app, 110, 30);
    let tabs = row_text(&buffer, 1);
    for label in ["Files", "Configs", "Song", "Library", "Export", "SFX"] {
        assert!(tabs.contains(label), "{label} missing from {tabs}");
    }
    #[cfg(windows)]
    assert!(tabs.contains("Chat"), "Chat missing from {tabs}");
    #[cfg(not(windows))]
    assert!(!tabs.contains("Chat"), "Chat hidden from {tabs}");
    let song_x = tabs.find(" Song ").expect("Song tab") as u16 + 1;
    assert!(buffer[(song_x, 1)].modifier.contains(Modifier::REVERSED));
    assert!(
        !buffer[(1, 1)].modifier.contains(Modifier::REVERSED),
        "Files is not highlighted at startup"
    );
}

#[test]
fn help_is_a_registry_overlay_that_toggles_and_stays_above_the_strip() {
    let (_directory, mut app, _log) = app();
    press(&mut app, ratatui::crossterm::event::KeyCode::Char('?'));
    assert_eq!(app.current_screen(), Screen::Help);
    let buffer = draw(&mut app, 100, 30);
    let content: String = (2u16..26).map(|y| row_text(&buffer, y)).collect();
    assert!(content.contains("Help"), "{content}");
    assert!(content.contains("Ctrl+S"), "{content}");
    assert!(row_text(&buffer, 26).contains('▄'), "strip still visible");

    press(&mut app, ratatui::crossterm::event::KeyCode::Esc);
    assert_ne!(app.current_screen(), Screen::Help);
}

#[test]
fn files_and_configs_tables_render_their_headers() {
    let (directory, mut app, _log) = app();
    super::seed_song(directory.path(), "Alpha");
    super::seed_sfx(directory.path(), "Noise");
    app.set_tab(Tab::Files);
    let buffer = draw(&mut app, 120, 30);
    let header = row_text(&buffer, 3);
    assert!(header.contains("name"), "{header}");
    assert!(header.contains("kind"), "{header}");
    assert!(header.contains("BPM"), "{header}");
    assert!(header.contains("bars"), "{header}");
    assert!(header.contains("patterns"), "{header}");
    assert!(header.contains("modified"), "{header}");
    let body: String = (4u16..24).map(|y| row_text(&buffer, y)).collect();
    assert!(body.contains("Alpha"), "{body}");
    assert!(body.contains("Noise"), "{body}");
    assert!(body.contains("sfx"), "{body}");
}

#[test]
fn clicking_a_tab_switches_pages() {
    let (_directory, mut app, _log) = app();
    let buffer = draw(&mut app, 100, 30);
    let export_x = row_text(&buffer, 1).find("Export").expect("tab") as u16;
    click(&mut app, export_x + 1, 1);
    assert_eq!(app.tab(), Tab::Export);
}

#[test]
fn the_strip_song_name_uses_the_title_before_the_filename() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.song.as_mut().unwrap().metadata.title = "Tune".to_owned();
    app.filename = Some("named".to_owned());
    let buffer = draw(&mut app, 120, 30);
    let sharp = row_text(&buffer, 27);
    assert!(sharp.contains("Tune"), "{sharp}");
    assert!(!sharp.contains("named"), "{sharp}");
}

#[test]
fn a_held_strip_key_stays_highlighted_until_release() {
    let (_directory, mut app, _log) = app();
    let buffer = draw(&mut app, 100, 30);
    assert_ne!(buffer[(2, 28)].bg, ratatui::style::Color::White);
    super::click(&mut app, 2, 28);
    let buffer = draw(&mut app, 100, 30);
    assert_eq!(buffer[(2, 28)].bg, ratatui::style::Color::White);
    app.handle_mouse(ratatui::crossterm::event::MouseEvent {
        kind: ratatui::crossterm::event::MouseEventKind::Up(
            ratatui::crossterm::event::MouseButton::Left,
        ),
        column: 2,
        row: 28,
        modifiers: ratatui::crossterm::event::KeyModifiers::NONE,
    });
    let buffer = draw(&mut app, 100, 30);
    assert_ne!(buffer[(2, 28)].bg, ratatui::style::Color::White);
}

#[test]
fn the_input_band_is_visibly_lit_on_the_keyboard() {
    let (_directory, mut app, _log) = app();
    let lit = ratatui::style::Color::Rgb(52, 52, 66);
    let neutral = ratatui::style::Color::Rgb(28, 28, 34);

    // Default octave 2: C2 (note 24) is at white cell 30, C0 (note 0) at cell 2.
    let buffer = draw(&mut app, 100, 30);
    assert_eq!(buffer[(30, 28)].bg, lit);
    assert_eq!(buffer[(2, 28)].bg, neutral);

    super::press_with(
        &mut app,
        ratatui::crossterm::event::KeyCode::Left,
        ratatui::crossterm::event::KeyModifiers::ALT,
    );
    super::press_with(
        &mut app,
        ratatui::crossterm::event::KeyCode::Left,
        ratatui::crossterm::event::KeyModifiers::ALT,
    );
    let buffer = draw(&mut app, 100, 30);
    assert_eq!(buffer[(2, 28)].bg, lit, "octave 0 lights C0");
    assert_eq!(buffer[(30, 28)].bg, neutral, "octave 2 is no longer lit");
}
