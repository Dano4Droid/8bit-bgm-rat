//! Song/app operations are rejected uniformly while SFX mode is active.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::json;

use super::{HttpResponse, StartedApp, TestRequest, exchange, started_app};
use crate::storage::{SETTINGS_FILE_NAME, SettingsStore};
use crate::ui::screen::Tab;

fn post(server: &mut StartedApp, operation: &str, body: serde_json::Value) -> HttpResponse {
    let request = TestRequest::post(&server.endpoint, operation, body.to_string());
    exchange(server, &request.render())
}

fn enter_sfx(app: &mut crate::ui::App) {
    app.set_tab(Tab::Files);
    app.handle_key(KeyEvent::new(KeyCode::Char('N'), KeyModifiers::NONE));
    assert!(app.sfx.is_some(), "SFX active");
    assert_eq!(app.tab(), Tab::Sfx);
}

fn assert_sfx_guard(response: &HttpResponse, label: &str) {
    assert_eq!(response.status, 404, "{label}: {response:?}");
    assert_eq!(
        response.json(),
        json!({
            "ok": false,
            "error": {
                "code": "not_found",
                "message": "not found: no song active (SFX mode)"
            }
        }),
        "{label}"
    );
}

#[test]
fn every_song_and_app_operation_is_rejected_while_sfx_is_active() {
    let mut server = started_app();
    let settings_path = server._directory.path().join(SETTINGS_FILE_NAME);
    let octave_before = SettingsStore::new(settings_path.clone())
        .load()
        .input_octave;
    enter_sfx(&mut server.app);
    assert!(server.app.sfx.is_some(), "SFX active");
    assert!(server.app.song.is_none(), "song dropped");
    let sfx_before = server.app.sfx.clone();

    let calls = [
        ("list_songs", json!({})),
        ("list_templates", json!({})),
        ("get_song", json!({})),
        ("get_song_generator", json!({})),
        ("get_settings", json!({})),
        ("get_playback", json!({})),
        ("get_library", json!({})),
        ("new_song", json!({})),
        ("save_song", json!({})),
        ("open_song", json!({"name": "Missing", "flags": {}})),
        ("stop_playback", json!({})),
        ("start_song_playback", json!({})),
        ("set_input_octave", json!({"input_octave": 4})),
        (
            "apply_ops",
            json!({"ops": [{"op": "set_song_metadata", "payload": {"title": "Nope"}}]}),
        ),
    ];
    for (operation, body) in calls {
        let response = post(&mut server, operation, body);
        assert_sfx_guard(&response, operation);
        assert!(server.app.song.is_none(), "{operation}: no song installed");
        assert_eq!(
            server.app.sfx.clone(),
            sfx_before,
            "{operation}: no SFX state mutated"
        );
        assert_eq!(
            SettingsStore::new(settings_path.clone())
                .load()
                .input_octave,
            octave_before,
            "{operation}: settings untouched"
        );
        assert!(
            !server._directory.path().join("Nope.bgmrat").exists()
                && !server._directory.path().join("Missing.bgmrat").exists(),
            "{operation}: no file written"
        );
    }
}

#[test]
fn api_works_again_after_closing_sfx_to_fresh_music_state() {
    let mut server = started_app();
    enter_sfx(&mut server.app);
    assert_sfx_guard(&post(&mut server, "get_song", json!({})), "sfx");

    server.app.close_sfx_to_music();
    assert!(server.app.sfx.is_none());
    assert!(server.app.song.is_some(), "fresh song restored");

    let response = post(&mut server, "get_song", json!({}));
    assert_eq!(response.status, 200, "{response:?}");
    let body = response.json();
    assert_eq!(body["ok"], true);
    assert_eq!(body["result"]["filename"], serde_json::Value::Null);

    let response = post(&mut server, "list_songs", json!({}));
    assert_eq!(response.status, 200, "{response:?}");
    assert_eq!(response.json()["ok"], true);
}
