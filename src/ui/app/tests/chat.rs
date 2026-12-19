//! Chat tab at the app seam: gating, focus precedence, transcript
//! rendering from the scripted fake runner, scrolling, one-run-at-a-time
//! and Stop. No live omp, no sidecar — those are later tickets.

use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use ratatui::style::Modifier;
use tempfile::TempDir;

use super::{app, click, press, press_with, wheel};
use crate::ui::App;
use crate::ui::chat::runner::ChatEvent;
use crate::ui::chat::state::{ChatFocus, HistoryKind, UsageTotals};
use crate::ui::screen::{SCREENS, Screen, Tab};
use crate::ui::test_support::{FakeChatHandle, FakeChatRunner, draw, row_text};

const SHIFT_CTRL: KeyModifiers = KeyModifiers::CONTROL.union(KeyModifiers::SHIFT);

fn chat_app() -> (TempDir, App, FakeChatHandle) {
    let (directory, mut app, _log) = app();
    super::chat_history::install_skill(directory.path());
    let (fake, handle) = FakeChatRunner::new();
    app.chat_runner = Box::new(fake);
    (directory, app, handle)
}

/// A chat app whose song is saved (Chat enabled), on the tab with the
/// input explicitly focused for tests that type prompts or edit text.
pub(super) fn enabled_app() -> (TempDir, App, FakeChatHandle) {
    let (directory, mut app, handle) = chat_app();
    assert!(app.save_to("ChatSong", None), "song saves");
    app.set_tab(Tab::Chat);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::Input);
    (directory, app, handle)
}

fn type_prompt(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

pub(super) fn send(app: &mut App, text: &str) {
    type_prompt(app, text);
    press(app, KeyCode::Enter);
}

fn emit(handle: &FakeChatHandle, event: ChatEvent) {
    handle.borrow().emit(event);
}

/// Every row of a 100x30 frame joined, for substring assertions.
pub(super) fn frame_text(app: &mut App) -> String {
    let buffer = draw(app, 100, 30);
    (0..30)
        .map(|y| row_text(&buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The input row of a 100x30 frame (content rows 2..26; input is last).
pub(super) fn input_row(app: &mut App) -> String {
    let buffer = draw(app, 100, 30);
    row_text(&buffer, 25)
}

/// Independent canonical-UUID check (lowercase 8-4-4-4-12 hex), so tests
/// never just re-ask the production validator.
pub(super) fn is_canonical_uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| {
            if [8, 13, 18, 23].contains(&index) {
                byte == b'-'
            } else {
                byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
            }
        })
}

#[test]
fn unsaved_song_shows_the_save_first_banner_and_refuses_to_send() {
    let (_directory, mut app, handle) = chat_app();
    app.set_tab(Tab::Chat);
    let text = frame_text(&mut app);
    assert!(text.contains("save the song first"), "{text}");

    // Blank Enter is ignored even here — no refusal entry for empty input.
    press(&mut app, KeyCode::Enter);
    let text = frame_text(&mut app);
    assert!(!text.contains("Save the song first to use Chat."), "{text}");

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::Input);
    send(&mut app, "hello chat");
    let text = frame_text(&mut app);
    assert!(text.contains("Save the song first to use Chat."), "{text}");
    assert!(handle.borrow().prompts.is_empty(), "nothing ran");
    assert!(input_row(&mut app).contains("hello chat"), "text kept");
}

#[test]
fn saving_enables_chat_and_dirty_keeps_it_enabled() {
    let (_directory, mut app, handle) = enabled_app();
    assert!(!frame_text(&mut app).contains("save the song first"));

    app.mark_edited();
    assert!(app.is_dirty());
    send(&mut app, "still enabled");
    assert_eq!(handle.borrow().prompts, ["still enabled"]);
}

#[test]
fn losing_the_saved_binding_disables_chat_again() {
    let (_directory, mut app, handle) = enabled_app();
    send(&mut app, "first");
    emit(&handle, ChatEvent::AgentEnd);

    app.new_song();
    app.tick();
    let text = frame_text(&mut app);
    assert!(text.contains("save the song first"), "{text}");
    send(&mut app, "second");
    assert_eq!(handle.borrow().prompts, ["first"], "no second run");
}

#[cfg(windows)]
#[test]
fn chat_is_the_last_tab_in_the_row_and_the_registry() {
    assert_eq!(Tab::ALL.len(), 7);
    assert_eq!(Tab::ALL[5], Tab::Sfx);
    assert_eq!(Tab::ALL[6], Tab::Chat);
    assert_eq!(Tab::Chat.label(), "Chat");
    assert_eq!(Tab::Chat.screen(), Screen::Chat);
    assert!(
        SCREENS
            .iter()
            .any(|entry| entry.screen == Screen::Chat && entry.title == "Chat")
    );
}

#[cfg(not(windows))]
#[test]
fn chat_is_hidden_on_non_windows_builds() {
    assert!(!Tab::ALL.contains(&Tab::Chat));
    assert!(!SCREENS.iter().any(|entry| entry.screen == Screen::Chat));
    let (_directory, mut app, _handle) = chat_app();
    for _ in 0..10 {
        press(&mut app, KeyCode::Char(']'));
        assert_ne!(app.tab(), Tab::Chat);
    }
    app.tab = Tab::Song;
    assert!(!frame_text(&mut app).contains("Chat"));
}

#[test]
fn input_focus_types_question_and_brackets_and_records_the_argv() {
    let (_directory, mut app, handle) = enabled_app();
    type_prompt(&mut app, "what? [x]");
    assert_eq!(app.tab(), Tab::Chat, "brackets typed, not tab switches");
    assert!(!app.help_open, "? typed, no help");
    assert!(input_row(&mut app).contains("what? [x]"));

    press(&mut app, KeyCode::Enter);
    let state = handle.borrow();
    assert_eq!(state.prompts, ["what? [x]"]);
    let argv = &state.argvs[0];
    assert_eq!(argv.len(), 9, "enabled argv shape: {argv:?}");
    assert_eq!(argv[..4], ["omp", "-p", "--mode", "json"]);
    assert_eq!(argv[4], "--session-id", "enabled runs resume a session");
    assert!(
        is_canonical_uuid(&argv[5]),
        "session id canonical: {argv:?}"
    );
    assert!(!argv.iter().any(|part| part == "--no-session"), "{argv:?}");
    assert_eq!(argv[6], "--approval-mode");
    assert_eq!(argv[7], "yolo");
    assert_eq!(argv[8], "what? [x]", "prompt stays positional last");
    assert!(!input_row(&mut app).contains("what? [x]"), "input cleared");
}

#[test]
fn enter_ignores_blank_and_refuses_over_4000_chars() {
    let (_directory, mut app, handle) = enabled_app();
    press(&mut app, KeyCode::Enter);
    type_prompt(&mut app, "   ");
    press(&mut app, KeyCode::Enter);
    assert!(handle.borrow().prompts.is_empty(), "blank never sends");

    let (_d2, mut app, handle) = enabled_app();
    type_prompt(&mut app, &"a".repeat(4001));
    press(&mut app, KeyCode::Enter);
    let text = frame_text(&mut app);
    assert!(text.contains("4000"), "{text}");
    assert!(handle.borrow().prompts.is_empty(), "over-long refused");
    assert!(input_row(&mut app).contains("aaaa"), "input kept");

    let (_d3, mut app, handle) = enabled_app();
    type_prompt(&mut app, &"b".repeat(4000));
    press(&mut app, KeyCode::Enter);
    assert_eq!(handle.borrow().prompts.len(), 1, "exactly 4000 sends");
}

#[test]
fn input_editing_keys_work_and_plain_arrows_never_change_octave() {
    let (_directory, mut app, _handle) = enabled_app();
    type_prompt(&mut app, "ab");
    press(&mut app, KeyCode::Left);
    type_prompt(&mut app, "X");
    assert!(input_row(&mut app).contains("aXb"));
    assert_eq!(app.input_octave(), 2, "plain Left/Right are editing");
}

#[test]
fn esc_from_input_without_a_run_moves_focus_and_keeps_the_text() {
    let (_directory, mut app, _handle) = enabled_app();
    type_prompt(&mut app, "draft");
    press(&mut app, KeyCode::Esc);
    assert_eq!(app.chat.focus, ChatFocus::Transcript);
    type_prompt(&mut app, "!");
    let row = input_row(&mut app);
    assert!(row.contains("draft") && !row.contains('!'), "{row}");

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::Neutral, "Transcript -> Neutral");
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::Input, "Neutral -> Input");
    type_prompt(&mut app, "!");
    assert!(input_row(&mut app).contains("draft!"));
}

#[test]
fn activation_enters_neutral_and_immediate_brackets_and_question_stay_shell_owned() {
    let (_directory, mut app, handle) = chat_app();
    assert!(app.save_to("ChatSong", None), "song saves");
    app.set_tab(Tab::Chat);
    assert_eq!(
        app.chat.focus,
        ChatFocus::Neutral,
        "activation never auto-focuses Input"
    );

    // `?` opens help from Neutral; closing returns to Chat Neutral.
    press(&mut app, KeyCode::Char('?'));
    assert!(app.help_open, "? opens help from Neutral");
    press(&mut app, KeyCode::Esc);
    assert!(!app.help_open);
    assert_eq!(app.chat.focus, ChatFocus::Neutral);

    // Printable keys and Enter are inert in Neutral: no typing, no send.
    type_prompt(&mut app, "nope");
    press(&mut app, KeyCode::Enter);
    assert!(input_row(&mut app).trim().ends_with('>'));
    assert!(handle.borrow().prompts.is_empty());

    #[cfg(windows)]
    {
        // The immediate bracket after arrival cycles past to the previous tab.
        press(&mut app, KeyCode::Char('['));
        assert_eq!(app.tab(), Tab::Export, "[ leaves Neutral Chat");
        press(&mut app, KeyCode::Char(']'));
        assert_eq!(app.tab(), Tab::Chat);
        assert_eq!(
            app.chat.focus,
            ChatFocus::Neutral,
            "re-entry resets to Neutral"
        );
    }
}

#[test]
fn neutral_tab_enters_input_and_shift_tab_reverses_and_brackets_type_once_focused() {
    let (_directory, mut app, _handle) = chat_app();
    assert!(app.save_to("ChatSong", None), "song saves");
    app.set_tab(Tab::Chat);
    assert_eq!(app.chat.focus, ChatFocus::Neutral);

    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::Input, "Neutral -> Input");
    type_prompt(&mut app, "what? [x]");
    assert_eq!(app.tab(), Tab::Chat, "brackets type in Input");
    assert!(!app.help_open, "? types in Input");
    assert!(input_row(&mut app).contains("what? [x]"));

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

    press(&mut app, KeyCode::BackTab);
    assert_eq!(app.chat.focus, ChatFocus::Transcript, "BackTab reverses");
    press(&mut app, KeyCode::BackTab);
    assert_eq!(app.chat.focus, ChatFocus::SessionId);
    press(&mut app, KeyCode::BackTab);
    assert_eq!(app.chat.focus, ChatFocus::Input);
    press_with(&mut app, KeyCode::Tab, KeyModifiers::SHIFT);
    assert_eq!(app.chat.focus, ChatFocus::Neutral, "Shift+Tab reverses");
}

#[test]
fn clicking_input_row_from_neutral_focuses_input_and_esc_moves_to_transcript() {
    let (_directory, mut app, _handle) = chat_app();
    assert!(app.save_to("ChatSong", None), "song saves");
    app.set_tab(Tab::Chat);
    let _ = draw(&mut app, 100, 30);
    click(&mut app, 10, 25);
    assert_eq!(app.chat.focus, ChatFocus::Input, "input row click");
    type_prompt(&mut app, "a");
    assert!(input_row(&mut app).contains("> a"));
    press(&mut app, KeyCode::Esc);
    assert_eq!(
        app.chat.focus,
        ChatFocus::Transcript,
        "idle Esc -> Transcript"
    );
}

#[test]
fn active_run_esc_stops_from_neutral_after_switching_back_to_chat() {
    let (_directory, mut app, handle) = enabled_app();
    send(&mut app, "work");
    assert_eq!(handle.borrow().prompts, ["work"]);

    app.set_tab(Tab::Files);
    app.set_tab(Tab::Chat);
    assert_eq!(app.chat.focus, ChatFocus::Neutral);
    press(&mut app, KeyCode::Esc);
    assert_eq!(handle.borrow().stops, 1, "Neutral Esc stops the run");
    assert!(frame_text(&mut app).contains("interrupted"));
}

#[test]
fn transcript_focus_restores_shell_meanings_of_question_and_brackets() {
    let (_directory, mut app, _handle) = enabled_app();
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::Transcript);

    press(&mut app, KeyCode::Char('?'));
    assert!(app.help_open, "? opens help from transcript focus");
    press(&mut app, KeyCode::Esc);
    assert!(!app.help_open);

    // Printable keys and Enter are inert here: the input stays empty.
    type_prompt(&mut app, "nope");
    press(&mut app, KeyCode::Enter);
    assert!(input_row(&mut app).trim().ends_with('>'));

    #[cfg(windows)]
    {
        press(&mut app, KeyCode::Char('['));
        assert_eq!(app.tab(), Tab::Export, "[ skips greyed SFX");
    }
}

#[test]
fn global_shortcuts_stay_global_from_input_focus() {
    let (_directory, mut app, _handle) = enabled_app();
    type_prompt(&mut app, "draft");
    press_with(&mut app, KeyCode::Right, KeyModifiers::ALT);
    assert_eq!(app.input_octave(), 3, "Alt+Right still shifts octave");
    assert!(input_row(&mut app).contains("draft"), "input untouched");

    app.mark_edited();
    press_with(&mut app, KeyCode::Char('s'), KeyModifiers::CONTROL);
    assert!(!app.is_dirty(), "Ctrl+S saved from chat input");

    press_with(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    assert!(app.should_quit(), "Ctrl+Q still quits");
}

#[test]
fn transcript_renders_every_line_kind_and_records_history() {
    let (_directory, mut app, handle) = enabled_app();
    send(&mut app, "make it sad");

    emit(&handle, ChatEvent::ThinkingDelta("pondering".into()));
    let buffer = draw(&mut app, 100, 30);
    let row = (0..30u16)
        .find(|y| row_text(&buffer, *y).contains("pondering"))
        .expect("live thinking row");
    let line = row_text(&buffer, row);
    let x = line.find("pondering").unwrap() as u16;
    assert!(
        buffer[(x, row)].modifier.contains(Modifier::DIM),
        "thinking is dimmed"
    );

    emit(&handle, ChatEvent::TextDelta("On it".into()));
    emit(
        &handle,
        ChatEvent::ToolStart {
            name: "bash".into(),
            detail: "ls".into(),
        },
    );
    crate::ui::chat::history::record_operation_summary(&mut app, "Set tempo 120".into());
    emit(
        &handle,
        ChatEvent::MessageEnd {
            text: "Done deal".into(),
        },
    );
    emit(
        &handle,
        ChatEvent::Usage(UsageTotals {
            input: 10,
            output: 5,
            total_tokens: 15,
            cost_total: 0.001,
        }),
    );
    emit(
        &handle,
        ChatEvent::Usage(UsageTotals {
            input: 90,
            output: 10,
            total_tokens: 100,
            cost_total: 0.002,
        }),
    );
    emit(&handle, ChatEvent::AgentEnd);

    let text = frame_text(&mut app);
    for expected in [
        "make it sad",
        "Set tempo 120",
        "Done deal",
        "bash",
        "115 tokens",
        "$0.0030",
    ] {
        assert!(text.contains(expected), "{expected} in:\n{text}");
    }
    assert!(!text.contains("running"), "run ended: {text}");

    let history: Vec<(HistoryKind, String)> = app
        .chat
        .history
        .iter()
        .map(|entry| (entry.kind, entry.text.clone()))
        .collect();
    assert_eq!(
        history,
        [
            (HistoryKind::Prompt, "make it sad".to_owned()),
            (HistoryKind::Operation, "Set tempo 120".to_owned()),
            (HistoryKind::Reply, "Done deal".to_owned()),
        ]
    );
}

#[test]
fn message_end_with_empty_text_uses_the_accumulated_delta_once() {
    let (_directory, mut app, handle) = enabled_app();
    send(&mut app, "hi");
    emit(&handle, ChatEvent::TextDelta("accumulated reply".into()));
    emit(
        &handle,
        ChatEvent::MessageEnd {
            text: String::new(),
        },
    );
    let text = frame_text(&mut app);
    assert_eq!(text.matches("accumulated reply").count(), 1, "{text}");
}

#[test]
fn error_events_render_and_end_the_run() {
    let (_directory, mut app, handle) = enabled_app();
    send(&mut app, "boom");
    emit(&handle, ChatEvent::Error("spawn exploded".into()));
    let text = frame_text(&mut app);
    assert!(text.contains("spawn exploded"), "{text}");
    assert!(!text.contains("running"), "{text}");

    send(&mut app, "again");
    assert_eq!(handle.borrow().prompts, ["boom", "again"], "next run free");
}

#[test]
fn a_failed_start_surfaces_in_the_tab_and_keeps_the_input() {
    let (_directory, mut app, handle) = enabled_app();
    handle.borrow_mut().fail_start = Some("omp not found".into());
    send(&mut app, "hello");
    assert!(frame_text(&mut app).contains("omp not found"));
    assert!(input_row(&mut app).contains("hello"), "input kept");

    handle.borrow_mut().fail_start = None;
    press(&mut app, KeyCode::Enter);
    assert_eq!(handle.borrow().prompts.len(), 1, "retry starts the run");
}

#[test]
fn one_run_at_a_time_and_esc_stops_as_interrupted_from_both_focuses() {
    let (_directory, mut app, handle) = enabled_app();
    send(&mut app, "first");
    let text = frame_text(&mut app);
    assert!(text.contains("running"), "indicator: {text}");
    assert!(text.contains("0s"), "elapsed: {text}");

    // Blank Enter while running is ignored, not refused with a message.
    press(&mut app, KeyCode::Enter);
    assert!(!frame_text(&mut app).contains("already in progress"));

    type_prompt(&mut app, "second");
    press(&mut app, KeyCode::Enter);
    let text = frame_text(&mut app);
    assert!(text.contains("already in progress"), "{text}");
    assert_eq!(handle.borrow().prompts, ["first"], "no second run");

    press(&mut app, KeyCode::Esc);
    assert_eq!(handle.borrow().stops, 1, "input-focus Esc stops");
    let text = frame_text(&mut app);
    assert!(text.contains("interrupted"), "{text}");
    assert!(!text.contains("running"), "{text}");
    assert!(input_row(&mut app).contains("second"), "input kept");

    press(&mut app, KeyCode::Enter);
    assert_eq!(handle.borrow().prompts, ["first", "second"]);
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Esc);
    assert_eq!(handle.borrow().stops, 2, "transcript-focus Esc stops");
    assert_eq!(frame_text(&mut app).matches("interrupted").count(), 2);
}

#[test]
fn changing_the_song_stops_the_run_as_interrupted() {
    let (_directory, mut app, handle) = enabled_app();
    send(&mut app, "work");
    app.new_song();
    app.tick();
    assert_eq!(handle.borrow().stops, 1);
    let text = frame_text(&mut app);
    assert!(text.contains("interrupted"), "{text}");
    assert!(text.contains("save the song first"), "now disabled: {text}");
}

#[test]
fn scrolling_follows_the_tail_and_pages_and_wheels_both_ways() {
    let (_directory, mut app, handle) = enabled_app();
    send(&mut app, "seed");
    for i in 0..30 {
        crate::ui::chat::history::record_operation_summary(&mut app, format!("opline{i:02}"));
    }
    emit(&handle, ChatEvent::AgentEnd);

    let text = frame_text(&mut app);
    assert!(text.contains("opline29"), "tail followed: {text}");
    assert!(!text.contains("opline00"), "{text}");

    press(&mut app, KeyCode::PageUp);
    let text = frame_text(&mut app);
    assert!(text.contains("opline00"), "paged to head: {text}");
    assert!(!text.contains("opline29"), "{text}");

    press(&mut app, KeyCode::PageDown);
    let text = frame_text(&mut app);
    assert!(text.contains("opline29"), "paged back to tail: {text}");

    wheel(&mut app, 10, 10, false);
    let text = frame_text(&mut app);
    assert!(!text.contains("opline29"), "wheel up scrolled: {text}");
    wheel(&mut app, 10, 10, true);
    assert!(frame_text(&mut app).contains("opline29"), "wheel down");
}

#[test]
fn clear_chat_resets_from_either_focus_but_never_while_running() {
    let (directory, mut app, handle) = enabled_app();
    let sidecar = directory.path().join("ChatSong.bgmrat-chat");
    send(&mut app, "live prompt");
    assert!(sidecar.exists(), "the sent prompt reached the sidecar");
    press_with(&mut app, KeyCode::Char('X'), SHIFT_CTRL);
    let text = frame_text(&mut app);
    assert!(
        text.contains("live prompt"),
        "ignored while running: {text}"
    );
    assert!(app.dialog.is_none(), "no confirmation while running");

    press(&mut app, KeyCode::Esc);
    press_with(&mut app, KeyCode::Char('X'), SHIFT_CTRL);
    // The prompt persisted a sidecar file, so clearing asks first and
    // Cancelling (the default focus) keeps everything.
    assert!(app.dialog.is_some(), "clear confirms when a sidecar exists");
    let text = frame_text(&mut app);
    assert!(text.contains("Clear chat history for ChatSong?"), "{text}");
    assert!(
        text.contains("live prompt"),
        "still there before confirm: {text}"
    );
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_none(), "dialog closed on cancel");
    let text = frame_text(&mut app);
    assert!(text.contains("live prompt"), "cancel kept the chat: {text}");
    assert!(sidecar.exists(), "cancel kept the sidecar");

    press_with(&mut app, KeyCode::Char('X'), SHIFT_CTRL);
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    let text = frame_text(&mut app);
    assert!(!text.contains("live prompt"), "cleared: {text}");
    assert!(!text.contains("interrupted"), "{text}");
    assert!(app.chat.history.is_empty(), "history reset too");
    assert!(!sidecar.exists(), "confirmed clear removes the sidecar");

    send(&mut app, "again");
    emit(&handle, ChatEvent::AgentEnd);
    let _ = frame_text(&mut app); // the loop drains the AgentEnd here
    assert!(sidecar.exists(), "second prompt persisted again");
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    press_with(&mut app, KeyCode::Char('X'), SHIFT_CTRL);
    assert!(app.dialog.is_some(), "transcript-focus clear also confirms");
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Enter);
    assert!(
        !frame_text(&mut app).contains("again"),
        "transcript-focus clear"
    );
    assert!(app.chat.history.is_empty());
    assert!(!sidecar.exists());
}

#[test]
fn clicking_input_and_transcript_areas_moves_focus() {
    let (_directory, mut app, _handle) = enabled_app();
    let _ = draw(&mut app, 100, 30);
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::Transcript);

    click(&mut app, 10, 25);
    assert_eq!(app.chat.focus, ChatFocus::Input, "input row click");
    type_prompt(&mut app, "a");
    assert!(input_row(&mut app).contains("> a"));

    let _ = draw(&mut app, 100, 30);
    click(&mut app, 10, 10);
    assert_eq!(app.chat.focus, ChatFocus::Transcript, "transcript click");
    type_prompt(&mut app, "b");
    let row = input_row(&mut app);
    assert!(row.contains("> a") && !row.contains('b'), "{row}");
}

#[test]
fn first_activation_lazily_starts_the_api_once() {
    let (_directory, mut app, _handle) = chat_app();
    assert!(app.save_to("ChatSong", None));
    assert!(app.api_endpoint().is_none(), "nothing bound yet");

    app.set_tab(Tab::Chat);
    let endpoint = app.api_endpoint().expect("api started on activation");
    assert!(endpoint.port > 0);
    assert!(endpoint.base_url.contains(&endpoint.port.to_string()));
    let port = endpoint.port;

    app.set_tab(Tab::Song);
    app.set_tab(Tab::Chat);
    assert_eq!(
        app.api_endpoint().map(|endpoint| endpoint.port),
        Some(port),
        "second activation reuses the server"
    );
}

#[test]
fn clear_chat_key_is_inert_off_the_chat_tab() {
    let (_directory, mut app, handle) = enabled_app();
    send(&mut app, "keep me");
    emit(&handle, ChatEvent::AgentEnd);
    let _ = frame_text(&mut app);

    app.set_tab(Tab::Files);
    press_with(&mut app, KeyCode::Char('X'), SHIFT_CTRL);
    app.set_tab(Tab::Chat);
    let text = frame_text(&mut app);
    assert!(text.contains("keep me"), "clear is Chat-scoped: {text}");
    assert_eq!(app.chat.history.len(), 1, "history untouched");
}
