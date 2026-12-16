//! The migrated operations over real HTTP: success envelopes read and mutate
//! the live app through the shared layer, structured operation errors keep
//! their codes, and execution happens only on the draining (UI) thread.

use std::time::{Duration, Instant};

use serde_json::json;

use super::{TestRequest, WAIT, exchange, pattern_name, started_app};
use crate::ui::api::wire::ServerTimeouts;

#[test]
fn list_songs_returns_the_ok_result_envelope() {
    let mut server = started_app();
    let request = TestRequest::post(&server.endpoint, "list_songs", "{}");
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 200, "{response:?}");
    let body = response.json();
    assert_eq!(body["ok"], true);
    assert_eq!(
        body["result"]["songs"],
        json!([]),
        "temp dir has no songs yet"
    );
    assert!(
        server.app.undo.is_empty() && !server.app.dirty,
        "a read touches nothing"
    );
}

#[test]
fn rename_pattern_mutates_through_the_shared_layer() {
    let mut server = started_app();
    let id = server.pattern_id;
    let previous = pattern_name(&server, id);
    let body = json!({ "pattern_id": id, "name": "Lead" }).to_string();
    let request = TestRequest::post(&server.endpoint, "rename_pattern", body);
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 200, "{response:?}");
    let result = &response.json()["result"];
    assert_eq!(result["pattern_id"], json!(id));
    assert_eq!(result["previous_name"], json!(previous));
    assert_eq!(result["name"], "Lead");
    assert_eq!(result["changed"], true);
    assert_eq!(result["summary"], "Renamed pattern \"Lead\"");
    assert_eq!(pattern_name(&server, id), "Lead");
    assert_eq!(
        server.app.undo.len(),
        1,
        "one snapshot, like the UI handler"
    );
    assert!(server.app.dirty);
}

#[test]
fn rename_pattern_validation_and_not_found_keep_their_codes() {
    let mut server = started_app();
    let before = pattern_name(&server, server.pattern_id);

    let body = json!({ "pattern_id": server.pattern_id, "name": "" }).to_string();
    let request = TestRequest::post(&server.endpoint, "rename_pattern", body);
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 400, "{response:?}");
    assert_eq!(response.error_code(), "validation_failed");
    assert_eq!(pattern_name(&server, server.pattern_id), before);

    let body = json!({ "pattern_id": 999_999, "name": "Lead" }).to_string();
    let request = TestRequest::post(&server.endpoint, "rename_pattern", body);
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 404, "{response:?}");
    assert_eq!(response.error_code(), "not_found");

    assert!(server.app.undo.is_empty() && !server.app.dirty);
}

#[test]
fn delete_pattern_without_confirm_is_confirmation_needed() {
    let mut server = started_app();
    super::reference_pattern(&mut server);
    let id = server.pattern_id;
    let body = json!({ "pattern_id": id }).to_string();
    let request = TestRequest::post(&server.endpoint, "delete_pattern", body);
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 409, "{response:?}");
    assert_eq!(response.error_code(), "confirmation_needed");
    assert!(
        server
            .app
            .song
            .as_ref()
            .is_some_and(|song| song.pattern(id).is_some()),
        "nothing was deleted"
    );
    assert!(server.app.undo.is_empty() && !server.app.dirty);
}

#[test]
fn delete_pattern_with_confirm_removes_slots_and_repairs_selection() {
    let mut server = started_app();
    super::reference_pattern(&mut server);
    let id = server.pattern_id;
    server.app.pool_selection = Some(id);
    let name = pattern_name(&server, id);
    let body = json!({ "pattern_id": id, "confirm": true }).to_string();
    let request = TestRequest::post(&server.endpoint, "delete_pattern", body);
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 200, "{response:?}");
    let result = &response.json()["result"];
    assert_eq!(result["pattern_id"], json!(id));
    assert_eq!(result["name"], json!(name));
    assert_eq!(result["removed_slots"], 2);
    assert!(
        server
            .app
            .song
            .as_ref()
            .is_some_and(|song| song.pattern(id).is_none())
    );
    assert_eq!(server.app.undo.len(), 1);
    assert!(server.app.dirty);
    assert_ne!(
        server.app.pool_selection,
        Some(id),
        "dangling selection is repaired like the UI handler does"
    );
}

#[test]
fn delete_missing_pattern_is_not_found() {
    let mut server = started_app();
    let body = json!({ "pattern_id": 424_242, "confirm": true }).to_string();
    let request = TestRequest::post(&server.endpoint, "delete_pattern", body);
    let response = exchange(&mut server, &request.render());
    assert_eq!(response.status, 404, "{response:?}");
    assert_eq!(response.error_code(), "not_found");
}

#[test]
fn execution_waits_for_the_ui_thread_drain() {
    // The single-writer proof: the server thread parses and queues the job,
    // but the pattern only changes once this thread drains the channel.
    let mut server = started_app();
    let id = server.pattern_id;
    let before = pattern_name(&server, id);
    let endpoint = server.endpoint.clone();
    let cert_der = server.app.api.cert_der().expect("running cert");
    let raw = TestRequest::post(
        &endpoint,
        "rename_pattern",
        json!({ "pattern_id": id, "name": "Lead" }).to_string(),
    )
    .render();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(super::raw_exchange(&endpoint, &cert_der, &raw));
    });

    let deadline = Instant::now() + WAIT;
    while server.app.api.queued_requests() == 0 {
        assert!(
            Instant::now() < deadline,
            "job never reached the UI channel"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(
        pattern_name(&server, id),
        before,
        "server thread mutated nothing before the drain"
    );
    assert!(receiver.try_recv().is_err(), "no reply before the drain");

    let response = super::pumped_recv(&mut server.app, &receiver);
    assert_eq!(response.status, 200, "{response:?}");
    assert_eq!(pattern_name(&server, id), "Lead");
}

#[test]
fn abandoned_job_never_executes_after_its_reply_times_out() {
    // The spec review's major: a job whose reply wait timed out was
    // reported failed (500) to its client, so draining it later must not
    // silently land the mutation.
    let mut server = started_app();
    server.app.stop_api();
    server
        .app
        .api
        .start_with_timeouts(ServerTimeouts {
            read: Duration::from_secs(5),
            write: Duration::from_secs(5),
            reply: Duration::from_millis(200),
            read_budget: Duration::from_secs(5),
        })
        .expect("restart with a short reply timeout");
    server.endpoint = server.app.api_endpoint().expect("endpoint").clone();

    let id = server.pattern_id;
    let before = pattern_name(&server, id);
    let endpoint = server.endpoint.clone();
    let cert_der = server.app.api.cert_der().expect("running cert");
    let raw = TestRequest::post(
        &endpoint,
        "rename_pattern",
        json!({ "pattern_id": id, "name": "Lead" }).to_string(),
    )
    .render();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(super::raw_exchange(&endpoint, &cert_der, &raw));
    });
    // Wait for the job to queue, then let the reply deadline pass WITHOUT
    // draining: the client must be answered with a failure first.
    let deadline = Instant::now() + WAIT;
    while server.app.api.queued_requests() == 0 {
        assert!(Instant::now() < deadline, "job never queued");
        std::thread::sleep(Duration::from_millis(2));
    }
    let response = loop {
        match receiver.try_recv() {
            Ok(response) => break response,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                assert!(Instant::now() < deadline, "client answered in time");
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => panic!("client vanished"),
        }
    };
    assert_eq!(response.status, 500, "{response:?}");
    assert_eq!(response.error_code(), "io_error");

    // Now the stale job is drained — and must be skipped, not executed.
    server.app.drain_api_requests();
    assert_eq!(
        pattern_name(&server, id),
        before,
        "abandoned rename never landed"
    );
    assert!(server.app.undo.is_empty() && !server.app.dirty);

    // The server is unharmed: a fresh, drained request succeeds.
    let raw = TestRequest::post(
        &server.endpoint,
        "rename_pattern",
        json!({ "pattern_id": id, "name": "Lead" }).to_string(),
    )
    .render();
    let response = exchange(&mut server, &raw);
    assert_eq!(response.status, 200, "{response:?}");
    assert_eq!(pattern_name(&server, id), "Lead");
}

#[test]
fn concurrent_clients_execute_sequentially_on_the_ui_thread() {
    let mut server = started_app();
    let id = server.pattern_id;
    let endpoint = server.endpoint.clone();
    let cert_der = server.app.api.cert_der().expect("running cert");
    let (sender, receiver) = std::sync::mpsc::channel();
    for name in ["Alpha", "Beta"] {
        let endpoint = endpoint.clone();
        let cert_der = cert_der.clone();
        let sender = sender.clone();
        let raw = TestRequest::post(
            &endpoint,
            "rename_pattern",
            json!({ "pattern_id": id, "name": name }).to_string(),
        )
        .render();
        std::thread::spawn(move || {
            let _ = sender.send(super::raw_exchange(&endpoint, &cert_der, &raw));
        });
    }
    drop(sender);
    let responses = [
        super::pumped_recv(&mut server.app, &receiver),
        super::pumped_recv(&mut server.app, &receiver),
    ];
    assert!(responses.iter().all(|r| r.status == 200), "{responses:?}");
    assert_eq!(
        server.app.undo.len(),
        2,
        "each rename took its own snapshot"
    );
    let final_name = pattern_name(&server, id);
    assert!(
        final_name == "Alpha" || final_name == "Beta",
        "{final_name}"
    );
}
