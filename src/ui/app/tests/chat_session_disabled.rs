//! `Ctrl+R` disabled (stateless) mode at the app seam: the per-song
//! toggle from any Chat focus, immediate persistence when a
//! non-malformed sidecar exists, memory-only state otherwise, the
//! disabled box rendering, and stateless runner argv. Shared box
//! helpers live in [`super::chat_session_box`]; the fake runner
//! stands in for omp.

use std::fs;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use ratatui::style::Modifier;
use tempfile::TempDir;

use super::chat::{enabled_app, is_canonical_uuid, send};
use super::chat_history::{
    discard, frame_text, install_skill, run, saved_app, send_and_finish, sidecar_path,
};
use super::chat_session_box::{
    CANDIDATE_B, SESSION_ALPHA, back_to_input, focus_session, replace_box, session_box_text,
    session_row, set_box,
};
use super::{press, press_with};
use crate::ui::App;
use crate::ui::chat::runner::ChatEvent;
use crate::ui::chat::state::ChatFocus;
use crate::ui::operations::OperationRequest;
use crate::ui::screen::Tab;
use crate::ui::test_support::{FakeChatRunner, draw};

const CONTROL: KeyModifiers = KeyModifiers::CONTROL;
const SHIFT_CTRL: KeyModifiers = KeyModifiers::CONTROL.union(KeyModifiers::SHIFT);

/// Press `Ctrl+R` (lowercase encoding).
fn ctrl_r(app: &mut App) {
    press_with(app, KeyCode::Char('r'), CONTROL);
}

/// Whether the rendered header shows the disabled hint.
fn disabled_shown(app: &mut App) -> bool {
    frame_text(app).contains("(disabled — no session)")
}

/// The parsed sidecar JSON for `name`.
fn sidecar_json(directory: &TempDir, name: &str) -> serde_json::Value {
    let raw = fs::read_to_string(sidecar_path(directory, name)).expect("sidecar readable");
    serde_json::from_str(&raw).expect("sidecar is plain JSON")
}

/// Seed `name`'s sidecar with one prompt entry and the given session
/// fields (a comma-free JSON fragment, possibly empty).
fn seed_session_sidecar(directory: &TempDir, name: &str, session_fields: &str) {
    let fields = if session_fields.is_empty() {
        String::new()
    } else {
        format!("{session_fields},")
    };
    let text = format!(
        r#"{{"version":1,{fields}"entries":[
          {{"kind":"prompt","text":"seeded prompt","timestamp":"2026-12-16T09:00:00Z"}}
        ]}}"#
    );
    fs::write(sidecar_path(directory, name), text).expect("seed sidecar");
}

/// Open `name` (already saved on disk) from a fresh app state.
fn open_saved(app: &mut App, name: &str) {
    app.new_song();
    run(
        app,
        OperationRequest::OpenSong {
            name: name.to_owned(),
            flags: discard(),
        },
    );
}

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
fn ctrl_r_toggles_from_any_focus_and_persists_immediately_when_a_sidecar_exists() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    seed_session_sidecar(
        &directory,
        "Alpha",
        &format!(r#""omp_session_id":"{SESSION_ALPHA}""#),
    );
    open_saved(&mut app, "Alpha");
    assert_eq!(session_box_text(&mut app), SESSION_ALPHA);
    assert!(!disabled_shown(&mut app), "starts enabled");
    assert!(
        frame_text(&mut app).contains("Ctrl+R"),
        "header hint mentions Ctrl+R"
    );

    // From Input focus: disables at once, same stored id, and the
    // sidecar on disk already carries the flag (entries preserved).
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app), "disabled hint shown");
    assert_eq!(
        session_box_text(&mut app),
        SESSION_ALPHA,
        "disabling preserves the stored id"
    );
    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(value["session_disabled"], true, "persisted immediately");
    assert_eq!(value["omp_session_id"], SESSION_ALPHA);
    assert_eq!(value["entries"][0]["text"], "seeded prompt");

    // From Session id focus the chord re-enables (focus unmoved).
    focus_session(&mut app);
    ctrl_r(&mut app);
    assert_eq!(app.chat.focus, ChatFocus::SessionId, "focus unmoved");
    assert!(!disabled_shown(&mut app), "re-enabled");
    assert_eq!(sidecar_json(&directory, "Alpha")["session_disabled"], false);
    assert_eq!(
        sidecar_json(&directory, "Alpha")["omp_session_id"],
        SESSION_ALPHA,
        "re-enable resumes the same stored id"
    );

    // From Transcript focus it disables again.
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.chat.focus, ChatFocus::Transcript);
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app), "transcript-focus toggle");

    // Typing the chord never types into the prompt or the box.
    assert_eq!(session_box_text(&mut app), SESSION_ALPHA);
}

#[test]
fn ctrl_r_without_a_sidecar_stays_memory_only_until_the_first_history_save() {
    let (directory, mut app, handle) = enabled_app();
    let stored = session_box_text(&mut app);
    assert!(is_canonical_uuid(&stored), "{stored}");
    assert!(
        !sidecar_path(&directory, "ChatSong").exists(),
        "no sidecar yet"
    );

    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app));
    assert!(
        !sidecar_path(&directory, "ChatSong").exists(),
        "the toggle alone creates no sidecar"
    );
    assert_eq!(session_box_text(&mut app), stored, "id preserved in memory");

    // The first send runs stateless, and its history save persists
    // the disabled flag with the unchanged stored id.
    send(&mut app, "stateless hello");
    let argv = &handle.borrow().argvs[0];
    assert_eq!(argv[4], "--no-session", "{argv:?}");
    assert!(
        !argv.iter().any(|part| part == "--session-id"),
        "no session id handed over: {argv:?}"
    );
    assert_eq!(argv.last().expect("prompt"), "stateless hello");
    handle.borrow().emit(ChatEvent::AgentEnd);
    let _ = frame_text(&mut app);
    let value = sidecar_json(&directory, "ChatSong");
    assert_eq!(value["session_disabled"], true);
    assert_eq!(value["omp_session_id"], stored, "stored id unchanged");
    assert_eq!(value["entries"][0]["text"], "stateless hello");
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
fn reopening_restores_disabled_state_and_reenable_resumes_the_stored_id() {
    let (directory, mut app, handle) = saved_app("Alpha");
    seed_session_sidecar(
        &directory,
        "Alpha",
        &format!(r#""omp_session_id":"{SESSION_ALPHA}","session_disabled":true"#),
    );
    open_saved(&mut app, "Alpha");
    assert!(disabled_shown(&mut app), "stored disabled flag restored");
    assert_eq!(session_box_text(&mut app), SESSION_ALPHA);

    ctrl_r(&mut app);
    assert!(!disabled_shown(&mut app));
    send(&mut app, "resume again");
    let argv = &handle.borrow().argvs[0];
    assert_eq!(argv[4], "--session-id", "{argv:?}");
    assert_eq!(argv[5], SESSION_ALPHA, "the same stored id resumes");
}

#[test]
fn ctrl_r_commits_a_valid_draft_and_abandons_invalid_or_empty_drafts() {
    let (directory, mut app, _handle) = saved_app("Alpha");
    seed_session_sidecar(
        &directory,
        "Alpha",
        &format!(r#""omp_session_id":"{SESSION_ALPHA}""#),
    );
    open_saved(&mut app, "Alpha");

    // A valid draft (spaced, uppercase) commits normalized and
    // persists with the toggle; the draft alone earlier persisted nothing.
    set_box(&mut app, "  BBBBBBBB-BBBB-BBBB-BBBB-BBBBBBBBBBBB  ");
    assert_eq!(
        sidecar_json(&directory, "Alpha")["omp_session_id"],
        SESSION_ALPHA,
        "draft edit alone never persists"
    );
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app));
    assert_eq!(
        session_box_text(&mut app),
        CANDIDATE_B,
        "box replaced with the normalized committed id"
    );
    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(value["omp_session_id"], CANDIDATE_B);
    assert_eq!(value["session_disabled"], true);

    // An invalid draft is abandoned: box and sidecar keep the stored id.
    ctrl_r(&mut app);
    assert!(!disabled_shown(&mut app), "re-enabled");
    replace_box(&mut app, "garbage!!");
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app));
    assert_eq!(
        session_box_text(&mut app),
        CANDIDATE_B,
        "invalid draft abandoned, stored id restored"
    );
    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(value["omp_session_id"], CANDIDATE_B, "never the garbage");
    assert_eq!(value["session_disabled"], true);

    // An empty draft is abandoned the same way.
    ctrl_r(&mut app);
    replace_box(&mut app, "   ");
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app));
    assert_eq!(session_box_text(&mut app), CANDIDATE_B);
    assert_eq!(
        sidecar_json(&directory, "Alpha")["omp_session_id"],
        CANDIDATE_B
    );
}

#[test]
fn disabled_send_ignores_box_drafts_and_keeps_the_stored_id() {
    // An invalid draft cannot reach a disabled send as validation:
    // toggling abandons it, the send runs stateless, stored id kept.
    let (directory, mut app, handle) = saved_app("Alpha");
    seed_session_sidecar(
        &directory,
        "Alpha",
        &format!(r#""omp_session_id":"{SESSION_ALPHA}""#),
    );
    open_saved(&mut app, "Alpha");
    set_box(&mut app, "not-a-uuid!");
    ctrl_r(&mut app);
    back_to_input(&mut app);
    send(&mut app, "stateless words");
    let text = frame_text(&mut app);
    assert!(
        !text.contains("Invalid session id"),
        "disabled send never validates the draft: {text}"
    );
    let argv = &handle.borrow().argvs[0];
    assert_eq!(argv[4], "--no-session", "{argv:?}");
    assert!(!argv.iter().any(|part| part == "--session-id"), "{argv:?}");
    handle.borrow().emit(ChatEvent::AgentEnd);
    let _ = frame_text(&mut app);
    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(
        value["omp_session_id"], SESSION_ALPHA,
        "stored id unchanged"
    );
    assert_eq!(value["session_disabled"], true);
    assert_eq!(session_box_text(&mut app), SESSION_ALPHA);

    // A valid draft committed by the toggle is what history saves
    // write; the disabled send itself commits nothing further.
    let (directory, mut app, handle) = saved_app("Beta");
    seed_session_sidecar(
        &directory,
        "Beta",
        r#""omp_session_id":"66666666-7777-4888-8999-000000000000""#,
    );
    open_saved(&mut app, "Beta");
    set_box(&mut app, CANDIDATE_B);
    ctrl_r(&mut app);
    back_to_input(&mut app);
    send(&mut app, "still stateless");
    let argv = &handle.borrow().argvs[0];
    assert_eq!(argv[4], "--no-session", "{argv:?}");
    assert!(!argv.iter().any(|part| part == "--session-id"), "{argv:?}");
    handle.borrow().emit(ChatEvent::AgentEnd);
    let _ = frame_text(&mut app);
    let value = sidecar_json(&directory, "Beta");
    assert_eq!(
        value["omp_session_id"], CANDIDATE_B,
        "the toggle-committed id, untouched by the send"
    );
    assert_eq!(value["session_disabled"], true);
}

#[test]
fn malformed_sidecar_toggle_and_edits_stay_memory_only_with_bytes_untouched() {
    let (directory, mut app, handle) = saved_app("Broken");
    seed_session_sidecar(&directory, "Broken", r#""omp_session_id":"not-a-uuid""#);
    let path = sidecar_path(&directory, "Broken");
    let before = fs::read(&path).expect("seeded bytes");
    open_saved(&mut app, "Broken");
    assert!(frame_text(&mut app).contains("malformed"));
    let shown = session_box_text(&mut app);
    assert!(is_canonical_uuid(&shown), "fresh id shown: {shown}");
    assert_ne!(shown, "not-a-uuid");

    // Edits and toggles work in memory; a valid draft even commits
    // in memory. The malformed bytes never change.
    focus_session(&mut app);
    replace_box(&mut app, CANDIDATE_B);
    ctrl_r(&mut app);
    assert!(disabled_shown(&mut app), "toggle works in memory");
    assert_eq!(session_box_text(&mut app), CANDIDATE_B);
    assert_eq!(fs::read(&path).expect("bytes"), before, "bytes untouched");
    ctrl_r(&mut app);
    assert!(!disabled_shown(&mut app));
    replace_box(&mut app, "drafty");
    assert_eq!(session_box_text(&mut app), "drafty", "edit is a draft");
    assert_eq!(fs::read(&path).expect("bytes"), before);
    ctrl_r(&mut app);
    assert_eq!(
        session_box_text(&mut app),
        CANDIDATE_B,
        "invalid draft abandoned in memory"
    );
    assert_eq!(fs::read(&path).expect("bytes"), before);

    // Sending is still blocked by the malformed sidecar, bytes intact.
    back_to_input(&mut app);
    send(&mut app, "anyone there");
    assert!(
        frame_text(&mut app).contains("before sending"),
        "malformed refusal still blocks"
    );
    assert!(handle.borrow().prompts.is_empty(), "nothing ran");
    assert_eq!(fs::read(&path).expect("bytes"), before);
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

#[test]
fn toggle_write_failure_shows_an_error_keeps_memory_state_and_retries_on_next_save() {
    let (directory, mut app, handle) = saved_app("Alpha");
    send_and_finish(&mut app, &handle, "seed prompt");
    let stored = session_box_text(&mut app);
    let path = sidecar_path(&directory, "Alpha");
    assert!(path.exists(), "first send created the sidecar");

    // A directory where the sidecar file belongs makes the atomic
    // rename fail; the in-memory toggle stays authoritative.
    fs::remove_file(&path).expect("remove seeded file");
    fs::create_dir(&path).expect("block the sidecar path");
    ctrl_r(&mut app);
    let text = frame_text(&mut app);
    assert!(
        text.contains("Could not save chat history"),
        "write failure reported: {text}"
    );
    assert!(disabled_shown(&mut app), "in-memory disabled state kept");
    assert_eq!(session_box_text(&mut app), stored);
    assert!(
        !directory.path().join("Alpha.bgmrat-chat.tmp").exists(),
        "failed atomic write cleans its temp file"
    );

    // Clearing the blocker lets the next history save retry and land
    // the toggled state, with the disabled send staying stateless.
    fs::remove_dir(&path).expect("unblock the sidecar path");
    send(&mut app, "retry stateless");
    let argv = &handle.borrow().argvs[1];
    assert_eq!(argv[4], "--no-session", "{argv:?}");
    handle.borrow().emit(ChatEvent::AgentEnd);
    let _ = frame_text(&mut app);
    let value = sidecar_json(&directory, "Alpha");
    assert_eq!(
        value["session_disabled"], true,
        "retry persisted the toggle"
    );
    assert_eq!(value["omp_session_id"], stored);
    assert_eq!(value["entries"][1]["text"], "retry stateless");
}
