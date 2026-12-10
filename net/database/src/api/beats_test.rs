//! Driven over the real router and a real `InMemoryBackend`, like `api/tests.rs`: the wire
//! shape is what the client and any reader depend on, and a mocked trait would not catch a
//! body the device cannot actually produce.

use super::*;
use crate::api::create_router;
use crate::backends::InMemoryBackend;
use axum::body::{Body, to_bytes};
use axum::http::Request;
use shared::liveness::{Liveness, PollStatus};
use tower::ServiceExt;

fn backend() -> Arc<dyn DatabaseBackend> {
    Arc::new(InMemoryBackend::new())
}

async fn send(db: &Arc<dyn DatabaseBackend>, method: &str, uri: &str, body: Body) -> (StatusCode, String) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(body)
        .unwrap();
    let response = create_router(db.clone()).oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 65536).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

async fn report(db: &Arc<dyn DatabaseBackend>, id: &str, body: &str) -> StatusCode {
    let uri = format!("/clients/{id}/heartbeat");
    send(db, "PUT", &uri, Body::from(body.to_string())).await.0
}

/// Read back through the backend: no route reads heartbeats since `GET /clients/heartbeats`
/// was deleted with no caller in the fleet.
async fn read(db: &Arc<dyn DatabaseBackend>) -> Vec<DeviceBeat> {
    db.get_heartbeats().await.unwrap()
}

/// A device names its poll, never its time. The `reported_ms` in the stored row has to be the
/// service's, so a report whose body carries no time at all still lands with one.
#[tokio::test]
async fn the_service_stamps_the_time_the_device_could_not_send() {
    let db = backend();
    let before = now_ms();
    assert_eq!(
        report(&db, "sim-device-1", r#"{"poll":{"last_ms":17,"interval_ms":250}}"#).await,
        StatusCode::OK
    );

    let stored = read(&db).await;
    assert_eq!(stored.len(), 1);
    assert!(stored[0].beat.reported_ms >= before, "not this service's clock: {stored:?}");
    assert_eq!(stored[0].beat.poll.unwrap().last_ms, 17, "the device's own poll survives");
}

/// The failure the ticket exists for, end to end over the wire: two devices reporting equally
/// recently, one whose poll loop has stopped, must not read the same.
#[tokio::test]
async fn a_stuck_loop_and_an_idle_one_read_differently() {
    let db = backend();
    let now = now_ms();
    let fresh = format!(r#"{{"poll":{{"last_ms":{},"interval_ms":250}}}}"#, now);
    let frozen = format!(r#"{{"poll":{{"last_ms":{},"interval_ms":250}}}}"#, now - 60_000);
    report(&db, "idle", &fresh).await;
    report(&db, "stuck", &frozen).await;

    let stored = read(&db).await;
    let verdicts: Vec<Liveness> =
        stored.iter().map(|b| b.beat.verdict(now_ms(), DEFAULT_SILENT_AFTER_MS)).collect();
    assert_eq!(stored[0].client_id, "idle", "ordered by client_id: {stored:?}");
    assert_eq!(verdicts, vec![Liveness::Polling, Liveness::Stuck]);
}

/// A transport that does not poll says so, and the null must survive the round trip — coming
/// back as a zeroed `PollStatus` would report it `Stuck`.
#[tokio::test]
async fn a_report_with_no_poll_stays_absent() {
    let db = backend();
    assert_eq!(report(&db, "pushed", r#"{"poll":null}"#).await, StatusCode::OK);
    let stored = read(&db).await;
    assert_eq!(stored[0].beat.poll, None);
    assert_eq!(stored[0].beat.verdict(now_ms(), DEFAULT_SILENT_AFTER_MS), Liveness::Polling);
}

/// One row per device however many times it reports, and the newest report is the one kept.
#[tokio::test]
async fn a_device_has_one_row_and_the_latest_report_wins() {
    let db = backend();
    report(&db, "sim-device-1", r#"{"poll":{"last_ms":1,"interval_ms":250}}"#).await;
    report(&db, "sim-device-1", r#"{"poll":{"last_ms":2,"interval_ms":250}}"#).await;

    let stored = read(&db).await;
    assert_eq!(stored.len(), 1, "a second report made a second device: {stored:?}");
    assert_eq!(stored[0].beat.poll.unwrap().last_ms, 2);
}

/// A device nobody has heard from has no row — and that is the third state. A reader seeing
/// a registered device absent from this list knows more than one seeing it stale.
#[tokio::test]
async fn a_device_that_never_reported_is_absent_rather_than_stale() {
    let db = backend();
    db.register_client("silent".to_string()).await.unwrap();
    assert!(read(&db).await.is_empty(), "registration is not a heartbeat");
}

/// `PollStatus` carries the device's own interval (S-119), so a slow-polling device is not
/// called stuck. Pinned over the wire because the interval is what makes the tolerance right.
#[tokio::test]
async fn a_slow_polling_device_keeps_its_own_tolerance() {
    let db = backend();
    let now = now_ms();
    let slow = format!(r#"{{"poll":{{"last_ms":{},"interval_ms":30000}}}}"#, now - 40_000);
    report(&db, "slow", &slow).await;

    let stored = read(&db).await;
    assert_eq!(stored[0].beat.poll.unwrap().interval_ms, 30_000);
    assert_eq!(
        stored[0].beat.verdict(now_ms(), DEFAULT_SILENT_AFTER_MS),
        Liveness::Polling,
        "40s since a poll is within two 30s intervals",
    );
    let stale = PollStatus { last_ms: now - 40_000, interval_ms: 250 };
    assert!(!stale.fresh_at(now_ms()), "the same age at a 250ms cadence IS stuck");
}
