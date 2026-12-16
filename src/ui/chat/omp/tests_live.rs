//! The optionally-live end-to-end proof: real omp against a started
//! API must edit the saved song and update transcript + sidecar.
//! Ignored by default; enable with `BGMRAT_OMP_BIN` pointing at the
//! real omp.exe and `cargo test -- --ignored`.

use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::OmpRunner;
use crate::ui::chat::state::LineKind;

/// Live end-to-end (ticket 11): real omp against a started API must
/// rename a pattern through the operation API, updating the song,
/// the transcript and the history sidecar. Enabled by pointing
/// `BGMRAT_OMP_BIN` at the real omp.exe and running with `--ignored`.
#[test]
#[ignore = "live omp run: set BGMRAT_OMP_BIN to the real omp.exe and run with --ignored"]
fn live_omp_edits_the_saved_song_through_the_api() {
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use crate::ui::App;
    use crate::ui::chat::skill::skill_path;
    use crate::ui::screen::Tab;
    use crate::ui::test_support::RecordingAudio;

    // Fail loudly rather than passing vacuously: this test only runs
    // when explicitly un-ignored, and then the binary must be named.
    let Ok(binary) = std::env::var("BGMRAT_OMP_BIN") else {
        panic!("BGMRAT_OMP_BIN must point at the real omp.exe for this live test");
    };
    let directory = TempDir::new().expect("temp workspace");
    let (audio, _calls) = RecordingAudio::new();
    let mut app = App::new(Box::new(audio), directory.path());
    app.chat_runner = Box::new(OmpRunner::with_executable(binary));
    assert!(app.save_to("LiveSong", None), "song saves");
    let skill_target = skill_path(directory.path());
    std::fs::create_dir_all(skill_target.parent().expect("skill parent")).expect("skill dirs");
    std::fs::write(
        &skill_target,
        include_str!("../../../../assets/omp-skills/bgmrat-api/SKILL.md"),
    )
    .expect("skill installed");
    app.set_tab(Tab::Chat);

    // A fresh song has no patterns, so ask for creation (the payload
    // shape is in the addendum's operation reference) rather than a
    // rename of a pattern 1 that does not exist.
    let prompt = "Create a new pattern named LiveProbe: use the bgmrat-api skill \
                  and call POST /op/new_pattern with {\"name\": \"LiveProbe\"} via \
                  curl --cacert and the BGMRAT_API environment variables, verify \
                  with a pattern read, then reply with the word done.";
    for ch in prompt.chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));

    let deadline = Instant::now() + Duration::from_secs(300);
    while app.chat.run.is_running() {
        app.drain_api_requests();
        app.drain_chat_events();
        assert!(
            Instant::now() < deadline,
            "live run timed out; transcript: {:?}",
            app.chat
                .entries
                .iter()
                .map(|entry| entry.text.clone())
                .collect::<Vec<_>>()
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    app.drain_api_requests();
    app.drain_chat_events();

    let renamed = app
        .song
        .as_ref()
        .expect("song open")
        .patterns
        .iter()
        .any(|pattern| pattern.name == "LiveProbe");
    let replied = app
        .chat
        .entries
        .iter()
        .any(|entry| entry.kind == LineKind::Assistant);
    let filename = app.filename().expect("saved binding").to_owned();
    let sidecar_text = std::fs::read_to_string(crate::ui::chat::sidecar::sidecar_path(
        directory.path(),
        &filename,
    ))
    .unwrap_or_default();
    // The prompt entry alone would mention LiveProbe, so require the
    // distinct operation and reply entries a real API edit produces,
    // with LiveProbe in one of them — not merely in the prompt echo.
    let sidecar: serde_json::Value =
        serde_json::from_str(&sidecar_text).expect("sidecar is valid JSON");
    let entries: Vec<(String, String)> = sidecar
        .get("entries")
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let kind = item.get("kind")?.as_str()?.to_owned();
                    let text = item
                        .get("text")
                        .or_else(|| item.get("summary"))
                        .and_then(serde_json::Value::as_str)?
                        .to_owned();
                    Some((kind, text))
                })
                .collect()
        })
        .unwrap_or_default();
    let kinds: Vec<&str> = entries.iter().map(|(kind, _)| kind.as_str()).collect();
    let history_ok = kinds.contains(&"prompt")
        && kinds.contains(&"operation")
        && kinds.contains(&"reply")
        && entries
            .iter()
            .filter(|(kind, _)| kind == "operation" || kind == "reply")
            .any(|(_, text)| text.contains("LiveProbe"));
    assert!(
        renamed && replied && history_ok,
        "renamed={renamed} replied={replied} history_ok={history_ok} kinds={kinds:?}\n\
         transcript: {:?}\nsidecar:\n{sidecar_text}",
        app.chat
            .entries
            .iter()
            .map(|entry| entry.text.clone())
            .collect::<Vec<_>>()
    );
}
