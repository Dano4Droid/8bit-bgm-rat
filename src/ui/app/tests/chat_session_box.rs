//! Editable session id box at the app seam: Tab/click focus, Esc
//! rules, editing keys, styling/cursor, Page keys and inert states.
//! Send-time validation/commit and draft lifecycle live in
//! [`super::chat_session_box_send`], which reuses the helpers here.
//! The scripted fake runner stands in for omp.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Position;
use ratatui::style::Modifier;

use super::chat::{enabled_app, is_canonical_uuid, send};
use super::chat_history::frame_text;
use super::{click, press, wheel};
use crate::ui::App;
use crate::ui::chat::runner::ChatEvent;
use crate::ui::chat::state::ChatFocus;
use crate::ui::mouse::MouseAction;
use crate::ui::screen::Tab;
use crate::ui::test_support::{draw, row_text};

pub(super) const SESSION_ALPHA: &str = "11111111-2222-4333-8444-555555555555";
pub(super) const SESSION_BETA: &str = "66666666-7777-4888-8999-000000000000";
pub(super) const CANDIDATE_B: &str = "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb";
pub(super) const CANDIDATE_C: &str = "cccccccc-cccc-cccc-cccc-cccccccccccc";

/// How many Delete-at-Home passes clear a box: comfortably more than
/// any draft these tests type (a full id is 36 chars).
const CLEAR_PASSES: usize = 90;

/// The rendered session row's text and its buffer y.
pub(super) fn session_row(buffer: &Buffer) -> (String, u16) {
    for y in buffer.area.y..buffer.area.bottom() {
        let row = row_text(buffer, y);
        if row.contains("Session id: ") {
            return (row, y);
        }
    }
    panic!("frame lacks a Session id line");
}

/// The rendered session box text (draft), without the disabled hint.
pub(super) fn session_box_text(app: &mut App) -> String {
    let buffer = draw(app, 100, 30);
    let (line, _y) = session_row(&buffer);
    let start = line.find("Session id: ").expect("prefix") + "Session id: ".len();
    let rest = &line[start..];
    rest.split("  (disabled")
        .next()
        .unwrap_or(rest)
        .trim_end()
        .to_owned()
}

pub(super) fn prompt_row(app: &mut App) -> String {
    row_text(&draw(app, 100, 30), 25)
}

pub(super) fn focus_session(app: &mut App) {
    for _ in 0..4 {
        if app.chat.focus == ChatFocus::SessionId {
            return;
        }
        press(app, KeyCode::Tab);
    }
    assert_eq!(app.chat.focus, ChatFocus::SessionId, "Tab into the box");
}

/// Replace the box contents; the box must already be focused.
pub(super) fn replace_box(app: &mut App, text: &str) {
    press(app, KeyCode::Home);
    for _ in 0..CLEAR_PASSES {
        press(app, KeyCode::Delete);
    }
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

pub(super) fn set_box(app: &mut App, text: &str) {
    focus_session(app);
    replace_box(app, text);
}

/// The session before moving on, from Session id focus.
pub(super) fn back_to_input(app: &mut App) {
    for _ in 0..4 {
        if app.chat.focus == ChatFocus::Input {
            return;
        }
        press(app, KeyCode::Tab);
    }
    assert_eq!(app.chat.focus, ChatFocus::Input);
}

fn cursor_state(app: &mut App) -> (Position, bool) {
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).expect("terminal");
    terminal.draw(|frame| app.draw(frame)).expect("draw");
    let backend = terminal.backend();
    (backend.cursor_position(), backend.cursor_visible())
}

/// Whether the first session-id character cell renders dimmed.
fn session_cell_dim(app: &mut App) -> bool {
    let buffer = draw(app, 100, 30);
    let (row, y) = session_row(&buffer);
    let x = (row.find("Session id: ").expect("prefix") + "Session id: ".len()) as u16;
    buffer[(x, y)].modifier.contains(Modifier::DIM)
}

#[test]
fn tab_cycles_input_session_transcript_and_click_focuses_the_box() {
    let (_directory, mut app, _handle) = enabled_app();
    assert_eq!(app.chat.focus, ChatFocus::Input);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::SessionId, "Input -> Session id");
    press(&mut app, KeyCode::Tab);
    assert_eq!(
        app.chat.focus,
        ChatFocus::Transcript,
        "Session id -> Transcript"
    );
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::Neutral, "Transcript -> Neutral");
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::Input, "Neutral -> Input");

    // Clicking the rendered session line focuses the box.
    let buffer = draw(&mut app, 100, 30);
    let (_row, y) = session_row(&buffer);
    click(&mut app, 20, y);
    assert_eq!(app.chat.focus, ChatFocus::SessionId, "session row click");
}

#[test]
fn session_focus_editing_keys_enter_is_ignored_and_sending_needs_input_focus() {
    let (_directory, mut app, handle) = enabled_app();
    set_box(&mut app, "ab?[]c");
    assert_eq!(session_box_text(&mut app), "ab?[]c", "shell keys typed");
    assert!(!app.help_open, "'?' typed, no help");
    assert_eq!(app.tab(), Tab::Chat, "'[' typed, no tab switch");

    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Delete);
    assert_eq!(session_box_text(&mut app), "b?[]c");
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(session_box_text(&mut app), "b?[]");
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Char('X'));
    assert_eq!(session_box_text(&mut app), "b?X[]", "insert at cursor");

    // Enter in the box never sends, wherever the prompt text is.
    press(&mut app, KeyCode::Enter);
    assert!(handle.borrow().prompts.is_empty(), "Enter in box ignored");
    assert_eq!(app.chat.focus, ChatFocus::SessionId, "focus unmoved");
    assert_eq!(session_box_text(&mut app), "b?X[]");

    // The draft survives the focus walk back to Input, where typing
    // goes to the prompt again. Enter there sends — with a valid
    // draft in the box, unlike the ignored Enter above.
    back_to_input(&mut app);
    assert_eq!(
        session_box_text(&mut app),
        "b?X[]",
        "draft persists across focus moves"
    );
    focus_session(&mut app);
    replace_box(&mut app, SESSION_BETA);
    back_to_input(&mut app);
    send(&mut app, "hi");
    assert_eq!(handle.borrow().prompts, ["hi"], "Input-focus Enter sends");
    assert_eq!(handle.borrow().argvs[0][5], SESSION_BETA);
}

#[test]
fn esc_in_session_returns_to_input_when_idle_and_stops_without_moving_when_running() {
    let (_directory, mut app, handle) = enabled_app();
    for c in "keep".chars() {
        press(&mut app, KeyCode::Char(c));
    }
    focus_session(&mut app);
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.chat.focus, ChatFocus::Input, "idle Esc -> Input");
    assert!(prompt_row(&mut app).contains("keep"), "prompt text kept");

    press(&mut app, KeyCode::Enter);
    assert_eq!(handle.borrow().prompts, ["keep"]);
    focus_session(&mut app);
    press(&mut app, KeyCode::Esc);
    assert_eq!(handle.borrow().stops, 1, "in-flight Esc stops the run");
    assert_eq!(
        app.chat.focus,
        ChatFocus::SessionId,
        "running Esc leaves focus in the box"
    );
    let text = frame_text(&mut app);
    assert!(text.contains("interrupted"), "{text}");
    assert!(!text.contains("running"), "{text}");
}

#[test]
fn session_box_style_and_cursor_follow_focus() {
    let (_directory, mut app, _handle) = enabled_app();
    assert!(session_cell_dim(&mut app), "unfocused box is dim");

    focus_session(&mut app);
    assert!(!session_cell_dim(&mut app), "focused enabled box is normal");
    let (position, visible) = cursor_state(&mut app);
    let buffer = draw(&mut app, 100, 30);
    let (row, y) = session_row(&buffer);
    let value_start = (row.find("Session id: ").expect("prefix") + "Session id: ".len()) as u16;
    assert!(visible, "cursor shown in the focused box");
    assert_eq!(position.y, y, "cursor on the session row");
    assert_eq!(
        position.x,
        value_start + 36,
        "cursor starts at the end of the id text"
    );
    press(&mut app, KeyCode::Home);
    let (position, visible) = cursor_state(&mut app);
    assert!(visible);
    assert_eq!(
        position,
        Position::new(value_start, y),
        "Home moves the cursor"
    );

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::Transcript);
    let (_position, visible) = cursor_state(&mut app);
    assert!(!visible, "no cursor from transcript focus");
    assert!(session_cell_dim(&mut app), "unfocused box dim again");
}

#[test]
fn page_keys_scroll_the_transcript_from_session_focus() {
    let (_directory, mut app, handle) = enabled_app();
    send(&mut app, "seed");
    for i in 0..30 {
        crate::ui::chat::history::record_operation_summary(&mut app, format!("opline{i:02}"));
    }
    handle.borrow().emit(ChatEvent::AgentEnd);
    let _ = frame_text(&mut app);

    focus_session(&mut app);
    press(&mut app, KeyCode::PageUp);
    let text = frame_text(&mut app);
    assert!(text.contains("opline00"), "paged to head: {text}");
    assert!(!text.contains("opline29"), "{text}");
    press(&mut app, KeyCode::PageDown);
    let text = frame_text(&mut app);
    assert!(text.contains("opline29"), "paged back to tail: {text}");

    wheel(&mut app, 10, 10, false);
    let text = frame_text(&mut app);
    assert!(!text.contains("opline29"), "wheel up still scrolls: {text}");
    wheel(&mut app, 10, 10, true);
    assert!(frame_text(&mut app).contains("opline29"), "wheel down");
}

#[test]
fn unsaved_box_is_dimmed_inert_and_discarded_on_rebind() {
    let (directory, mut app, _log) = super::app();
    super::chat_history::install_skill(directory.path());
    let (fake, _handle) = crate::ui::test_support::FakeChatRunner::new();
    app.chat_runner = Box::new(fake);
    app.set_tab(Tab::Chat);

    let shown = session_box_text(&mut app);
    assert!(is_canonical_uuid(&shown), "fresh uuid shown: {shown}");
    assert!(session_cell_dim(&mut app), "unsaved box dimmed");

    focus_session(&mut app);
    press(&mut app, KeyCode::Char('z'));
    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Backspace);
    assert_eq!(
        session_box_text(&mut app),
        shown,
        "edits inert while unsaved"
    );
    assert!(session_cell_dim(&mut app), "still dimmed when focused");
    let (_position, visible) = cursor_state(&mut app);
    assert!(!visible, "no cursor in the inert unsaved box");

    assert!(app.save_to("NowSaved", None), "saving binds a conversation");
    press(&mut app, KeyCode::Tab); // Session -> Transcript after the rebind
    press(&mut app, KeyCode::Tab); // Transcript -> Input
    let rebound = session_box_text(&mut app);
    assert!(is_canonical_uuid(&rebound), "{rebound}");
    assert_ne!(
        rebound, shown,
        "the unsaved generated id was discarded on rebind"
    );
}

#[test]
fn edits_are_inert_while_running_but_focus_may_enter() {
    let (_directory, mut app, handle) = enabled_app();
    let stored = session_box_text(&mut app);
    send(&mut app, "work");
    assert_eq!(handle.borrow().prompts, ["work"]);

    focus_session(&mut app);
    assert!(
        session_cell_dim(&mut app),
        "the inert running box renders dim even when focused"
    );
    let (_position, visible) = cursor_state(&mut app);
    assert!(!visible, "no cursor while edits are inert");
    press(&mut app, KeyCode::Char('z'));
    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Delete);
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Enter);
    assert_eq!(
        session_box_text(&mut app),
        stored,
        "edits and Enter inert while running"
    );
    assert_eq!(handle.borrow().prompts, ["work"], "Enter started nothing");

    // Esc stops the run (staying in the box); edits work again after.
    press(&mut app, KeyCode::Esc);
    assert_eq!(handle.borrow().stops, 1);
    assert_eq!(app.chat.focus, ChatFocus::SessionId);
    press(&mut app, KeyCode::Home);
    press(&mut app, KeyCode::Char('z'));
    assert!(
        session_box_text(&mut app).starts_with('z'),
        "idle again: the box edits"
    );
}

/// Type a draft into the focused prompt input.
fn type_draft(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

#[test]
fn wrapped_draft_grows_the_input_area_and_keeps_row_25_last() {
    let (_directory, mut app, _handle) = enabled_app();
    // At 100 columns the draft area fits 98 text columns: the second
    // 60-char word wraps onto a continuation row above row 25.
    type_draft(&mut app, &format!("{} {}", "a".repeat(60), "b".repeat(60)));

    let buffer = draw(&mut app, 100, 30);
    let first = row_text(&buffer, 24);
    let last = row_text(&buffer, 25);
    assert!(first.contains("> aaaa"), "prefixed first row: {first}");
    assert!(last.contains("bbbb"), "continuation row: {last}");
    assert!(!last.contains("aaaa"), "first word stays above: {last}");

    let (position, visible) = cursor_state(&mut app);
    assert!(visible, "focused input shows the cursor");
    let b_start = last.find("bbbb").expect("second word") as u16;
    assert_eq!(
        position,
        Position {
            x: b_start + 60,
            y: 25
        }
    );
}

#[test]
fn wrapped_draft_window_follows_cursor_to_the_end_and_back_home() {
    let (_directory, mut app, _handle) = enabled_app();
    let draft = [
        "a".repeat(60),
        "b".repeat(60),
        "c".repeat(60),
        "d".repeat(60),
    ]
    .join(" ");
    type_draft(&mut app, &draft);

    // Four visual rows, three shown: the tail window at the end.
    let buffer = draw(&mut app, 100, 30);
    assert!(
        row_text(&buffer, 23).contains("bbbb"),
        "window top is row two"
    );
    assert!(row_text(&buffer, 25).contains("dddd"), "cursor row is last");
    let (position, visible) = cursor_state(&mut app);
    assert!(visible);
    assert_eq!(position.y, 25);

    press(&mut app, KeyCode::Home);
    let buffer = draw(&mut app, 100, 30);
    let first = row_text(&buffer, 23);
    assert!(first.contains("> aaaa"), "Home tops the window: {first}");
    assert!(row_text(&buffer, 25).contains("cccc"), "third row shown");
    assert!(!row_text(&buffer, 25).contains("dddd"), "fourth row hidden");
    let (position, visible) = cursor_state(&mut app);
    assert!(visible);
    let a_start = first.find("aaaa").expect("first word") as u16;
    assert_eq!(position, Position { x: a_start, y: 23 });
}

#[test]
fn clicking_any_wrapped_input_row_focuses_the_input() {
    let (_directory, mut app, _handle) = enabled_app();
    type_draft(&mut app, &format!("{} {}", "a".repeat(60), "b".repeat(60)));
    let _ = draw(&mut app, 100, 30);
    assert_eq!(
        app.mouse.action_at(10, 24),
        Some(MouseAction::ChatFocusInput),
        "first wrapped row is inside the input rect"
    );
    assert_eq!(
        app.mouse.action_at(10, 25),
        Some(MouseAction::ChatFocusInput),
        "last wrapped row is inside the input rect"
    );
    assert_ne!(
        app.mouse.action_at(10, 23),
        Some(MouseAction::ChatFocusInput),
        "the row above stays with the transcript"
    );

    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::Transcript);
    let _ = draw(&mut app, 100, 30);
    click(&mut app, 10, 24);
    assert_eq!(
        app.chat.focus,
        ChatFocus::Input,
        "wrapped row click focuses"
    );
}
