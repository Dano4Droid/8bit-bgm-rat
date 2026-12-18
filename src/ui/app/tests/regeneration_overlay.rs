//! Ticket 04: the Regeneration overlay opened from the Song page pattern pool.
//! Behavior is asserted through the render/interaction seam and the shared
//! operation results; the overlay form itself stays local to the app.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};

use super::{app, generated, press, press_with};
use crate::ui::screen::{Screen, Tab};
use crate::ui::song::SongPane;
use crate::ui::test_support::{draw, row_text};

fn regen_target(app: &mut crate::ui::App) -> u64 {
    generated(app);
    app.tab = Tab::Song;
    app.song_focus = SongPane::Pool;
    let id = app.song.as_ref().expect("song").patterns[0].id;
    app.pool_selection = Some(id);
    id
}

fn frame_lines(app: &mut crate::ui::App) -> Vec<String> {
    let buffer = draw(app, 100, 60);
    (0..60).map(|y| row_text(&buffer, y)).collect()
}

#[test]
fn pool_r_opens_the_pattern_overlay_with_its_title_and_esc_restores_the_song() {
    let (_directory, mut app, _log) = app();
    let id = regen_target(&mut app);
    let before = app.song.clone();
    let undo = app.undo.len();
    let dirty = app.is_dirty();

    press(&mut app, KeyCode::Char('r'));
    assert!(app.regeneration.is_some(), "r opens the overlay");
    assert_eq!(app.current_screen(), Screen::Regeneration);

    let name = app.song.as_ref().unwrap().patterns[0].name.clone();
    let lines = frame_lines(&mut app);
    let joined = lines.join("\n");
    assert!(
        joined.contains(&format!("Regeneration — pattern {id} ({name})")),
        "title in frame: {joined}"
    );
    for label in [
        "seed",
        "keep seed",
        "bass",
        "drums",
        "bass quantize",
        "melody tone",
        "sub tone",
        "lowest note",
        "density",
        "use 16ths",
        "transpose",
        "default layout",
        "bass row",
        "drums row",
        "freeze melody",
        "freeze bass",
        "freeze sub",
        "freeze drums",
        "freeze reverb",
        "freeze timing",
        "freeze channel 1",
        "freeze channel 4",
        "Preview candidate",
        "Commit regeneration",
        "Close",
    ] {
        assert!(
            lines.iter().any(|line| line.contains(label)),
            "{label} rendered in:\n{joined}"
        );
    }
    assert!(
        lines
            .iter()
            .any(|line| line.contains("seed") && line.contains("(blank)")),
        "blank seed renders (blank)"
    );

    press(&mut app, KeyCode::Esc);
    assert!(app.regeneration.is_none(), "Esc closes the overlay");
    assert_eq!(app.current_screen(), Screen::Song);
    assert_eq!(app.tab(), Tab::Song);
    assert_eq!(app.song_focus, SongPane::Pool);
    assert_eq!(app.pool_selection, Some(id));
    assert_eq!(app.song, before, "closing has no song side effects");
    assert_eq!(app.undo.len(), undo);
    assert_eq!(app.is_dirty(), dirty);

    // The existing pool action button opens the same target via a mouse click.
    let buffer = draw(&mut app, 100, 30);
    let (x, y) = find_text(&buffer, "[Regenerate]").expect("pool action bar has Regenerate");
    super::click(&mut app, x, y);
    assert!(
        app.regeneration.is_some(),
        "Regenerate button opens overlay"
    );
    let lines = frame_lines(&mut app);
    assert!(
        lines
            .join("\n")
            .contains(&format!("Regeneration — pattern {id} ({name})")),
        "button opens the selected pattern"
    );
    // The Close action row closes with no side effects.
    press(&mut app, KeyCode::Up);
    press(&mut app, KeyCode::Enter);
    assert!(app.regeneration.is_none(), "Close action closes");
    assert_eq!(app.song, before);
}

fn find_text(buffer: &ratatui::buffer::Buffer, needle: &str) -> Option<(u16, u16)> {
    let area = buffer.area;
    for y in area.y..area.bottom() {
        let text = row_text(buffer, y);
        if let Some(index) = text.find(needle) {
            return Some((area.x + index as u16 + 1, y));
        }
    }
    None
}

#[test]
fn the_open_overlay_owns_content_input_and_blocks_song_keys_and_tracker_shortcuts() {
    let (directory, mut app, _log) = app();
    let id = regen_target(&mut app);
    let before = app.song.clone();
    let undo = app.undo.len();
    let _ = directory;
    press(&mut app, KeyCode::Char('r'));
    assert!(app.regeneration.is_some());

    for key in [
        KeyCode::Char('w'),
        KeyCode::Char('n'),
        KeyCode::Char('b'),
        KeyCode::Char('d'),
        KeyCode::Char('c'),
        KeyCode::Char('e'),
        KeyCode::Tab,
        KeyCode::Delete,
        KeyCode::F(2),
    ] {
        press(&mut app, key);
    }
    press_with(&mut app, KeyCode::Char('r'), KeyModifiers::CONTROL);
    press_with(
        &mut app,
        KeyCode::Char('R'),
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    );
    press_with(&mut app, KeyCode::Char('e'), KeyModifiers::CONTROL);

    assert!(app.regeneration.is_some(), "overlay stays open");
    assert_eq!(app.current_screen(), Screen::Regeneration);
    assert_eq!(app.tab(), Tab::Song, "tab keys are swallowed");
    assert_eq!(app.song_focus, SongPane::Pool);
    assert!(!app.warnings_open, "w is swallowed");
    assert_eq!(app.song, before, "no song side effect from swallowed keys");
    assert_eq!(app.undo.len(), undo);
    assert_eq!(app.pool_selection, Some(id));
    assert_eq!(app.tab(), Tab::Song);
}
