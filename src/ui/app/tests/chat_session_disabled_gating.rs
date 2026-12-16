//! `Ctrl+R` gating and inertness at the app seam: the chord is
//! inert while running or unsaved, chat-only and accepted in every
//! case/Shift encoding, and preempted by dialog, song-info, help
//! and tracker/generator overlays; the disabled box renders dimmed
//! and cursorless. Toggle/persistence/draft semantics live in
//! [`super::chat_session_disabled`], which owns the shared helpers.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use ratatui::style::Modifier;

use super::chat::{enabled_app, is_canonical_uuid, send};
use super::chat_history::{install_skill, saved_app, send_and_finish, sidecar_path};
use super::chat_session_box::{focus_session, session_box_text, session_row};
use super::chat_session_disabled::{ctrl_r, disabled_shown, sidecar_json};
use super::{press, press_with};
use crate::ui::App;
use crate::ui::screen::Tab;
use crate::ui::test_support::{FakeChatRunner, draw};

const CONTROL: KeyModifiers = KeyModifiers::CONTROL;
const SHIFT_CTRL: KeyModifiers = KeyModifiers::CONTROL.union(KeyModifiers::SHIFT);

/// Whether the first session-id character cell renders dimmed.
fn session_cell_dim(app: &mut App) -> bool {
    let buffer: Buffer = draw(app, 100, 30);
    let (row, y) = session_row(&buffer);
    let x = (row.find("Session id: ").expect("prefix") + "Session id: ".len()) as u16;
    buffer[(x, y)].modifier.contains(Modifier::DIM)
}

/// Whether the terminal cursor is shown after a draw.
fn cursor_shown(app: &mut App) -> bool {
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).expect("terminal");
    terminal.draw(|frame| app.draw(frame)).expect("draw");
    terminal.backend().cursor_visible()
}

#[test]
fn disabled_box_is_dimmed_inert_and_cursorless_but_ctrl_r_reenables_it() {
    let (_directory, mut app, _handle) = enabled_app();
    let stored = session_box_text(&mut app);
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app));

    focus_session(&mut app);
    assert!(session_cell_dim(&mut app), "disabled box dimmed");
    assert!(!cursor_shown(&mut app), "no cursor in the disabled box");
    press(&mut app, KeyCode::Char('z'));
    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        session_box_text(&mut app),
        stored,
        "edits inert while disabled"
    );

    ctrl_r(&mut app);
    assert!(!disabled_shown(&mut app), "Ctrl+R re-enables from the box");
    assert!(!session_cell_dim(&mut app), "focused enabled box is normal");
    assert!(cursor_shown(&mut app), "cursor returns on re-enable");
    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Char('z'));
    assert!(
        session_box_text(&mut app).starts_with('z'),
        "edits work again after re-enable"
    );
}

#[test]
fn ctrl_r_is_inert_while_running_and_while_the_song_is_unsaved() {
    let (_directory, mut app, handle) = enabled_app();
    let stored = session_box_text(&mut app);
    send(&mut app, "work");
    assert_eq!(handle.borrow().prompts, ["work"]);
    ctrl_r(&mut app);
    assert!(!disabled_shown(&mut app), "inert from Input while running");
    focus_session(&mut app);
    ctrl_r(&mut app);
    assert!(
        !disabled_shown(&mut app),
        "inert from Session id while running"
    );
    assert_eq!(session_box_text(&mut app), stored);
    press(&mut app, KeyCode::Esc);
    assert_eq!(handle.borrow().stops, 1, "Esc stopped the run");
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app), "toggle works again once idle");

    // Unsaved song: inert from any focus, the shown id untouched.
    let (directory, mut app, _log) = super::app();
    install_skill(directory.path());
    let (fake, _handle) = FakeChatRunner::new();
    app.chat_runner = Box::new(fake);
    app.set_tab(Tab::Chat);
    let shown = session_box_text(&mut app);
    assert!(is_canonical_uuid(&shown), "{shown}");
    ctrl_r(&mut app);
    assert!(!disabled_shown(&mut app), "inert while unsaved");
    assert_eq!(session_box_text(&mut app), shown);
    focus_session(&mut app);
    ctrl_r(&mut app);
    assert!(!disabled_shown(&mut app), "still inert from the box");
    assert_eq!(session_box_text(&mut app), shown);
}

#[test]
fn ctrl_r_is_chat_only_and_accepts_uppercase_and_shift_encodings() {
    let (directory, mut app, _handle) = enabled_app();
    let stored = session_box_text(&mut app);

    app.set_tab(Tab::Songs);
    ctrl_r(&mut app);
    app.set_tab(Tab::Chat);
    assert!(
        !disabled_shown(&mut app),
        "off the Chat tab the chord is inert"
    );
    assert_eq!(session_box_text(&mut app), stored);

    // Uppercase R without the SHIFT flag (some terminals).
    press_with(&mut app, KeyCode::Char('R'), CONTROL);
    assert!(disabled_shown(&mut app), "uppercase R encoding accepted");
    // Uppercase R with SHIFT.
    press_with(&mut app, KeyCode::Char('R'), SHIFT_CTRL);
    assert!(!disabled_shown(&mut app), "Shift+uppercase R accepted");
    // Lowercase r with SHIFT.
    press_with(&mut app, KeyCode::Char('r'), SHIFT_CTRL);
    assert!(disabled_shown(&mut app), "Shift+lowercase r accepted");
    ctrl_r(&mut app);
    assert!(!disabled_shown(&mut app));
    assert_eq!(session_box_text(&mut app), stored);
    assert!(
        !sidecar_path(&directory, "ChatSong").exists(),
        "encoding toggles created no sidecar"
    );
}

#[test]
fn ctrl_r_is_preempted_by_dialog_song_info_help_and_overlays() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send_and_finish(&mut app, &handle, "seed prompt");
    let stored = session_box_text(&mut app);
    assert!(sidecar_path(&directory, "Alpha").exists());

    // A confirmation dialog owns input.
    press_with(&mut app, KeyCode::Char('X'), SHIFT_CTRL);
    assert!(app.dialog.is_some(), "clear confirmation open");
    ctrl_r(&mut app);
    assert!(!disabled_shown(&mut app), "dialog preempts Ctrl+R");
    assert!(app.dialog.is_some(), "dialog unmoved");
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_none(), "dialog cancelled");

    // Help open.
    app.help_open = true;
    ctrl_r(&mut app);
    assert!(!disabled_shown(&mut app), "help preempts Ctrl+R");
    assert!(app.help_open, "help unmoved");
    app.help_open = false;

    // Song-info popup.
    app.song_info = true;
    ctrl_r(&mut app);
    assert!(!disabled_shown(&mut app), "song-info preempts Ctrl+R");
    app.song_info = false;

    // Tracker overlay owns the chord (its own Ctrl+R meaning).
    app.new_empty_pattern();
    let pattern_id = app
        .song
        .as_ref()
        .expect("song open")
        .patterns
        .first()
        .expect("a pattern exists")
        .id;
    crate::ui::tracker::open(&mut app, pattern_id, None);
    assert!(app.tracker.is_some());
    ctrl_r(&mut app);
    assert!(!disabled_shown(&mut app), "tracker overlay preempts Ctrl+R");
    assert!(app.tracker.is_some(), "tracker still open");
    crate::ui::tracker::close(&mut app);

    // Generator overlay owns the chord (its own Ctrl+R meaning).
    crate::ui::generator::open(&mut app, crate::ui::generator::GeneratorTarget::Song);
    assert!(app.generator.is_some());
    ctrl_r(&mut app);
    assert!(
        !disabled_shown(&mut app),
        "generator overlay preempts Ctrl+R"
    );
    assert!(app.generator.is_some(), "generator still open");
    crate::ui::generator::close(&mut app);

    // Unpreempted at last: the toggle lands and persists immediately.
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app));
    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(value["session_disabled"], true);
    assert_eq!(value["omp_session_id"], stored);
}
