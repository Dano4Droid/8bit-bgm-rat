//! Chat history sidecar at the app seam: restore on open/switch,
//! malformed blocking and Clear chat reset, and prompt/operation/reply
//! persistence. The scripted fake runner stands in for the agent; the
//! app stays the sole writer. File-lifecycle hooks (rename/delete/
//! Save As) are in [`super::chat_history_files`], which reuses the
//! helpers here.

use std::fs;
use std::path::PathBuf;

use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use tempfile::TempDir;

use super::{app, press, press_with};
use crate::ui::App;
use crate::ui::chat::runner::ChatEvent;
use crate::ui::chat::state::{HistoryKind, UsageTotals};
use crate::ui::chat::timestamp::parse_timestamp;
use crate::ui::operations::{ConfirmFlags, OperationRequest, execute};
use crate::ui::screen::Tab;
use crate::ui::test_support::{FakeChatHandle, FakeChatRunner, draw, row_text};

const SHIFT_CTRL: KeyModifiers = KeyModifiers::CONTROL.union(KeyModifiers::SHIFT);

fn chat_app() -> (TempDir, App, FakeChatHandle) {
    let (directory, mut app, _log) = app();
    install_skill(directory.path());
    let (fake, handle) = FakeChatRunner::new();
    app.chat_runner = Box::new(fake);
    (directory, app, handle)
}

/// Install a minimal bgmrat-api skill in the workspace so sends pass
/// the installed-skill gate.
pub(super) fn install_skill(directory: &std::path::Path) {
    let target = crate::ui::chat::skill::skill_path(directory);
    std::fs::create_dir_all(target.parent().expect("skill parent")).expect("skill dirs");
    std::fs::write(&target, "# bgmrat-api (test install)\n").expect("skill file");
}

/// A chat app whose song `name` is saved and open on the Chat tab.
pub(super) fn saved_app(name: &str) -> (TempDir, App, FakeChatHandle) {
    let (directory, mut app, handle) = chat_app();
    assert!(app.save_to(name, None), "song saves");
    app.set_tab(Tab::Chat);
    press(&mut app, KeyCode::Tab);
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

pub(super) fn emit(handle: &FakeChatHandle, event: ChatEvent) {
    handle.borrow().emit(event);
}

/// Send a prompt and close the run immediately.
pub(super) fn send_and_finish(app: &mut App, handle: &FakeChatHandle, text: &str) {
    send(app, text);
    emit(handle, ChatEvent::AgentEnd);
    let _ = frame_text(app);
}

pub(super) fn frame_text(app: &mut App) -> String {
    let buffer = draw(app, 100, 30);
    (0..30)
        .map(|y| row_text(&buffer, y))
        .collect::<Vec<_>>()
        .join("\n")
}

fn input_row(app: &mut App) -> String {
    let buffer = draw(app, 100, 30);
    row_text(&buffer, 25)
}

pub(super) fn sidecar_path(directory: &TempDir, name: &str) -> PathBuf {
    directory.path().join(format!("{name}.bgmrat-chat"))
}

/// The (kind, text) pairs the app believes are in history right now.
pub(super) fn memory_history(app: &App) -> Vec<(HistoryKind, String)> {
    app.chat
        .history
        .iter()
        .map(|entry| (entry.kind, entry.text.clone()))
        .collect()
}

/// The (kind, payload) pairs stored in `name`'s sidecar file.
pub(super) fn file_entries(directory: &TempDir, name: &str) -> Vec<(String, String)> {
    let raw = fs::read_to_string(sidecar_path(directory, name)).expect("sidecar readable");
    let value: serde_json::Value = serde_json::from_str(&raw).expect("sidecar is plain JSON");
    assert_eq!(value["version"], 1, "schema version on disk");
    value["entries"]
        .as_array()
        .expect("entries array")
        .iter()
        .map(|entry| {
            let kind = entry["kind"].as_str().expect("kind").to_owned();
            let timestamp = entry["timestamp"].as_str().expect("timestamp");
            assert!(
                parse_timestamp(timestamp).is_some(),
                "stored timestamp is ISO-8601 UTC: {timestamp}"
            );
            let payload = if kind == "operation" {
                entry["summary"].clone()
            } else {
                entry["text"].clone()
            };
            (kind, payload.as_str().expect("payload text").to_owned())
        })
        .collect()
}

pub(super) fn discard() -> ConfirmFlags {
    ConfirmFlags {
        discard: true,
        ..ConfirmFlags::none()
    }
}

pub(super) fn run(app: &mut App, request: OperationRequest) {
    execute(app, request).expect("operation succeeds");
}

/// Compact the clear-chat confirmation: focus falls on Cancel, so the
/// confirm choice is one Left, then Enter.
fn confirm_clear(app: &mut App) {
    press(app, KeyCode::Left);
    press(app, KeyCode::Enter);
}

pub(super) const ALPHA_HISTORY: &str = r#"{"version":1,"entries":[
  {"kind":"prompt","text":"alpha old prompt","timestamp":"2026-12-16T09:00:00Z"},
  {"kind":"operation","summary":"Set tempo 120","timestamp":"2026-12-16T09:01:00Z"},
  {"kind":"reply","text":"alpha old reply","timestamp":"2026-12-16T09:02:00Z"}
]}"#;

#[test]
fn reopening_and_switching_songs_restores_the_bound_sidecar() {
    let (directory, mut app, handle) = saved_app("Alpha");
    fs::write(sidecar_path(&directory, "Alpha"), ALPHA_HISTORY).expect("seed sidecar");

    // Reopen Alpha: its history comes back, timestamps preserved.
    app.new_song();
    run(
        &mut app,
        OperationRequest::OpenSong {
            name: "Alpha".to_owned(),
            flags: discard(),
        },
    );
    let text = frame_text(&mut app);
    for expected in ["alpha old prompt", "Set tempo 120", "alpha old reply"] {
        assert!(text.contains(expected), "{expected} restored: {text}");
    }
    assert_eq!(
        memory_history(&app),
        [
            (HistoryKind::Prompt, "alpha old prompt".to_owned()),
            (HistoryKind::Operation, "Set tempo 120".to_owned()),
            (HistoryKind::Reply, "alpha old reply".to_owned()),
        ]
    );
    assert_eq!(app.chat.history[0].timestamp, "2026-12-16T09:00:00Z");

    // A new prompt lands in Alpha's sidecar only.
    send_and_finish(&mut app, &handle, "alpha new prompt");
    assert_eq!(file_entries(&directory, "Alpha").len(), 4);

    // Save As to the brand-new Beta carries Alpha's conversation there:
    // the sidecar moves, so Beta starts with Alpha's four entries.
    run(
        &mut app,
        OperationRequest::SaveSongAs {
            name: "Beta".to_owned(),
            flags: ConfirmFlags::none(),
        },
    );
    assert_eq!(
        memory_history(&app).len(),
        4,
        "Beta carries the conversation"
    );
    assert!(!sidecar_path(&directory, "Alpha").exists(), "sidecar moved");
    assert_eq!(file_entries(&directory, "Beta").len(), 4);
    send_and_finish(&mut app, &handle, "beta prompt");
    assert_eq!(file_entries(&directory, "Beta").len(), 5);

    // Switching back to Alpha starts fresh: its sidecar moved to Beta.
    run(
        &mut app,
        OperationRequest::OpenSong {
            name: "Alpha".to_owned(),
            flags: discard(),
        },
    );
    let text = frame_text(&mut app);
    assert!(!text.contains("alpha old prompt"), "{text}");
    assert!(!text.contains("beta prompt"), "no cross-song leak: {text}");
    assert!(memory_history(&app).is_empty(), "Alpha starts fresh");

    // And forward to Beta again: the carried conversation is there.
    run(
        &mut app,
        OperationRequest::OpenSong {
            name: "Beta".to_owned(),
            flags: discard(),
        },
    );
    let text = frame_text(&mut app);
    assert!(text.contains("beta prompt"), "{text}");
    assert!(text.contains("alpha old prompt"), "carried history: {text}");
    assert_eq!(memory_history(&app).len(), 5);

    // A new untitled song clears the conversation and disables Chat.
    app.new_song();
    assert!(app.chat.history.is_empty());
    assert!(frame_text(&mut app).contains("save the song first"));
}

#[test]
fn missing_sidecar_means_a_fresh_conversation_that_persists_on_send() {
    let (directory, mut app, handle) = saved_app("Fresh");
    assert!(!sidecar_path(&directory, "Fresh").exists());
    assert!(app.chat.history.is_empty());
    assert!(app.chat.sidecar_error.is_none());

    send_and_finish(&mut app, &handle, "first words");
    assert_eq!(
        file_entries(&directory, "Fresh"),
        [("prompt".to_owned(), "first words".to_owned())]
    );
}

#[test]
fn prompt_operation_and_reply_are_persisted_by_the_app_alone() {
    let (directory, mut app, handle) = saved_app("ChatSong");
    send(&mut app, "make it sad");
    emit(
        &handle,
        ChatEvent::ToolStart {
            name: "bash".into(),
            detail: "curl".into(),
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
            input: 3,
            output: 2,
            total_tokens: 5,
            cost_total: 0.001,
        }),
    );
    emit(&handle, ChatEvent::AgentEnd);
    let _ = frame_text(&mut app);

    // The file mirrors the in-memory history exactly: the runner's tool
    // activity never reaches it, and no entry appears that the app did
    // not record itself.
    assert_eq!(
        file_entries(&directory, "ChatSong"),
        [
            ("prompt".to_owned(), "make it sad".to_owned()),
            ("operation".to_owned(), "Set tempo 120".to_owned()),
            ("reply".to_owned(), "Done deal".to_owned()),
        ]
    );
    let remembered: Vec<(String, String)> = memory_history(&app)
        .into_iter()
        .map(|(kind, text)| {
            (
                match kind {
                    HistoryKind::Prompt => "prompt",
                    HistoryKind::Operation => "operation",
                    HistoryKind::Reply => "reply",
                }
                .to_owned(),
                text,
            )
        })
        .collect();
    assert_eq!(file_entries(&directory, "ChatSong"), remembered);
    assert!(
        !directory.path().join("ChatSong.bgmrat-chat.tmp").exists(),
        "atomic write leaves no temp file"
    );
}

#[test]
fn malformed_sidecar_blocks_sending_preserves_bytes_and_clear_resets_it() {
    let (directory, mut app, handle) = chat_app();
    assert!(app.save_to("Broken", None));
    let path = sidecar_path(&directory, "Broken");
    fs::write(&path, b"{not json").expect("seed malformed sidecar");
    app.new_song();
    run(
        &mut app,
        OperationRequest::OpenSong {
            name: "Broken".to_owned(),
            flags: discard(),
        },
    );
    app.set_tab(Tab::Chat);
    assert_eq!(
        app.chat.focus,
        crate::ui::chat::ChatFocus::Neutral,
        "activation enters Neutral"
    );
    press(&mut app, KeyCode::Tab);

    let text = frame_text(&mut app);
    assert!(text.contains("malformed"), "visible error: {text}");

    send(&mut app, "hello?");
    let text = frame_text(&mut app);
    assert!(
        text.contains("malformed"),
        "refusal names the cause: {text}"
    );
    assert!(handle.borrow().prompts.is_empty(), "nothing ran");
    assert!(input_row(&mut app).contains("hello?"), "input kept");
    assert_eq!(
        fs::read(&path).expect("file preserved"),
        b"{not json",
        "blocked send never overwrites the malformed file"
    );

    // Clear confirms (the file exists); cancelling changes nothing.
    press_with(&mut app, KeyCode::Char('X'), SHIFT_CTRL);
    assert!(app.dialog.is_some(), "malformed clear confirms");
    press(&mut app, KeyCode::Enter);
    assert!(app.dialog.is_none());
    assert_eq!(fs::read(&path).expect("still there"), b"{not json");
    assert!(
        app.chat.sidecar_error.is_some(),
        "still blocked after cancel"
    );

    // Confirming resets: file gone, block lifted, sending works again.
    press_with(&mut app, KeyCode::Char('X'), SHIFT_CTRL);
    confirm_clear(&mut app);
    assert!(!path.exists(), "confirmed clear removed the malformed file");
    assert!(app.chat.sidecar_error.is_none());
    assert!(app.chat.history.is_empty());

    press(&mut app, KeyCode::Enter);
    assert_eq!(
        handle.borrow().prompts,
        ["hello?"],
        "the kept input sends after the reset"
    );
    assert_eq!(
        file_entries(&directory, "Broken"),
        [("prompt".to_owned(), "hello?".to_owned())],
        "a fresh valid sidecar replaces the malformed one"
    );
}

#[test]
fn schema_invalid_sidecar_is_malformed_at_open_too() {
    let (directory, mut app, handle) = chat_app();
    assert!(app.save_to("Future", None));
    fs::write(
        sidecar_path(&directory, "Future"),
        r#"{"version":2,"entries":[]}"#,
    )
    .expect("seed wrong-version sidecar");
    app.new_song();
    run(
        &mut app,
        OperationRequest::OpenSong {
            name: "Future".to_owned(),
            flags: discard(),
        },
    );
    app.set_tab(Tab::Chat);
    press(&mut app, KeyCode::Tab);
    assert!(frame_text(&mut app).contains("malformed"));
    send(&mut app, "anyone there");
    assert!(
        handle.borrow().prompts.is_empty(),
        "blocked like garbage JSON"
    );
}

#[test]
fn clear_without_a_sidecar_file_resets_immediately_without_confirming() {
    let (directory, mut app, handle) = saved_app("ChatSong");
    send_and_finish(&mut app, &handle, "temporary");
    fs::remove_file(sidecar_path(&directory, "ChatSong"))
        .expect("external removal leaves no file to confirm over");

    press_with(&mut app, KeyCode::Char('X'), SHIFT_CTRL);
    assert!(app.dialog.is_none(), "no file, no confirmation");
    assert!(app.chat.history.is_empty(), "conversation reset");
    assert!(!frame_text(&mut app).contains("temporary"));
}

#[test]
fn a_blank_operation_summary_is_never_recorded_or_persisted() {
    let (directory, mut app, handle) = saved_app("ChatSong");
    send(&mut app, "do a thing");
    // A whitespace-only summary must not reach history: the sidecar
    // loader rejects blank payloads, so recording one would make the
    // app's own file load as malformed next time.
    crate::ui::chat::history::record_operation_summary(&mut app, "   ".into());
    crate::ui::chat::history::record_operation_summary(&mut app, "  Set tempo 120  ".into());
    emit(&handle, ChatEvent::AgentEnd);
    let _ = frame_text(&mut app);

    assert_eq!(
        memory_history(&app),
        [
            (HistoryKind::Prompt, "do a thing".to_owned()),
            (HistoryKind::Operation, "Set tempo 120".to_owned()),
        ],
        "blank dropped, real summary trimmed and kept"
    );
    assert_eq!(
        file_entries(&directory, "ChatSong"),
        [
            ("prompt".to_owned(), "do a thing".to_owned()),
            ("operation".to_owned(), "Set tempo 120".to_owned()),
        ],
        "the persisted file passes its own loader"
    );
}

#[test]
fn a_sidecar_save_failure_is_shown_but_keeps_the_conversation_and_run() {
    let (directory, mut app, handle) = saved_app("Alpha");
    // A directory where the sidecar file belongs makes the atomic
    // rename fail without touching the in-memory history.
    fs::create_dir(sidecar_path(&directory, "Alpha")).expect("block the sidecar path");

    send(&mut app, "hello anyway");
    let text = frame_text(&mut app);
    assert!(text.contains("Could not save chat history"), "{text}");
    assert_eq!(
        handle.borrow().prompts,
        ["hello anyway"],
        "the run still starts"
    );
    assert_eq!(
        memory_history(&app),
        [(HistoryKind::Prompt, "hello anyway".to_owned())],
        "in-memory history stays authoritative"
    );
    assert!(
        !directory.path().join("Alpha.bgmrat-chat.tmp").exists(),
        "failed atomic write cleans its temp file"
    );
}
