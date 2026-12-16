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

    let Ok(binary) = std::env::var("BGMRAT_OMP_BIN") else {
        eprintln!("BGMRAT_OMP_BIN unset; skipping live run");
        return;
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

    let prompt = "Rename pattern 1 to LiveProbe: use the bgmrat-api skill and call \
                  POST /op/rename_pattern with the BGMRAT_API environment variables \
                  via curl --cacert, then reply with the word done.";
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
    let sidecar = std::fs::read_to_string(crate::ui::chat::sidecar::sidecar_path(
        directory.path(),
        &filename,
    ))
    .unwrap_or_default();
    let history_ok =
        sidecar.contains("LiveProbe") || sidecar.contains("rename") || sidecar.contains("Rename");
    assert!(
        renamed && replied && history_ok,
        "renamed={renamed} replied={replied} history_ok={history_ok}\n\
         transcript: {:?}\nsidecar:\n{sidecar}",
        app.chat
            .entries
            .iter()
            .map(|entry| entry.text.clone())
            .collect::<Vec<_>>()
    );
}
