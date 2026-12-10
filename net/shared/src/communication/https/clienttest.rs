//! Moved out of `client.rs` (S-156), which was at 307 of the 314-line error threshold
//! before this file existed. Behaviour-preserving: the same tests against the same
//! `super::*`, plus the S-156 routing test that would not have fitted.

use super::*;
use crate::state_db::ClientState;

/// The regression S-156 exists for. `StateUpdate` fell into `_ => Ok(())`, so a device
/// reported PROCESSING, was told the report landed, and the `clients` table never moved.
/// Pointed at a closed port on purpose: the assertion is that the transport TRIED and said
/// what happened — a silent `Ok` here is the bug, not a passing test.
#[tokio::test]
async fn a_state_update_is_no_longer_acknowledged_without_being_sent() {
    let mut client = HttpsClientCommunication::new();
    client.state = StateLink::new("http://127.0.0.1:1".to_string());
    *client.client_id.lock().await = Some("sim-device-1".to_string());

    let update = Message::StateUpdate {
        client_id: "sim-device-1".to_string(),
        state: ClientState::PROCESSING,
    };
    assert!(client.send(update).await.is_err(), "dropped silently again");
}

/// A device with no connected identity has no state to report, and must not invent one from
/// the message body: `client_id` there is the sender naming itself, which is not evidence.
#[tokio::test]
async fn an_unconnected_transport_reports_nothing() {
    let client = HttpsClientCommunication::new();
    let update = Message::StateUpdate {
        client_id: "someone-else".to_string(),
        state: ClientState::AVAILABLE,
    };
    let refused = client.send(update).await.expect_err("no identity, no report");
    assert!(refused.to_string().contains("Not connected"), "{refused}");
}

/// S-119: the host sets this interval because it pays for it. Every rejected form
/// falls back to what the client did before the parameter existed, and a fleet that
/// polled on 0 ms would hammer the queue instead.
#[test]
fn the_poll_interval_comes_from_the_environment_or_stays_at_the_old_default() {
    let read = HttpsClientCommunication::parse_poll_interval;
    assert_eq!(read(Some(" 20 ")), 20, "the host's value, whitespace and all");
    for bad in [None, Some(""), Some("0"), Some("soon")] {
        assert_eq!(read(bad), DEFAULT_POLL_INTERVAL_MS, "{bad:?} is not an interval");
    }
}

#[test]
fn test_https_client_creation() {
    let client = HttpsClientCommunication::new();
    assert!(client.is_connected());
}

/// S-116: two slots, two values. `operation` names the work (what
/// `DeviceValidator::can_execute` gates on), `payload` says how long it takes. This read
/// dropped `payload`, so `assigned_minutes` was handed `"transfer"` and found no duration.
#[test]
fn a_polled_task_keeps_its_operation_name_and_its_payload_apart() {
    let body = serde_json::json!({"status": "task_assigned", "task": {
        "task_id": "wf-7-op1", "workflow_id": "wf-7",
        "operation": "transfer", "payload": r#"{"duration_min":60.0}"#}});
    let parsed = HttpsClientCommunication::parse_task_from_response(&body);
    let Some(Message::TaskAssignment { task_type, payload, .. }) = parsed else {
        panic!("an assigned task must parse");
    };
    assert_eq!(task_type, "transfer", "the validator gates on the operation name");
    assert_eq!(payload.as_deref(), Some(r#"{"duration_min":60.0}"#));
}
