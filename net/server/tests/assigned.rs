//! S-147: the archive only accepts outcomes for tasks this server actually assigned.
//!
//! `POST /tasks/<any-id>/complete` used to record ANY id. Measured 2026-09-03 while verifying
//! S-145: 1200 POSTs carrying invented ids (`s145-probe-1..1200`) all answered
//! `200 {"status":"recorded"}` and all 1200 landed in `stamps`. `/fail` is the same door.
//!
//! What is asserted here is the transition, not the SQL: `set_task_completed` writes the status
//! row and the stamp under one call, so a status table with no row for the id is proof the write
//! never happened. The rows themselves are the live-fleet check's business — an
//! `InMemoryStateDatabase` refuses stamps outright, which is why no test here can read one back.

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use server::api::routes::{AppState, create_router};
use server::coordinator::{ClientManager, ServerTaskQueue, TaskHandler};
use shared::state_db::InMemoryStateDatabase;
use shared::task_queue::TaskAssignment;
use std::sync::Arc;
use tower::util::ServiceExt;

fn state() -> AppState {
    let clients = Arc::new(ClientManager::new(Arc::new(InMemoryStateDatabase::new())));
    AppState {
        task_handler: Arc::new(TaskHandler::new(clients)),
        task_queue: Arc::new(ServerTaskQueue::new()),
    }
}

/// A one-task batch: `POST /tasks/submit/batch` is the only submission route, the one the host
/// uses (`/tasks/submit`, which these tests used to post to, was deleted with no caller left).
fn assignment(task_id: &str) -> String {
    serde_json::to_string(&[TaskAssignment {
        task_id: task_id.to_string(),
        workflow_id: "simtile-greedy-7".to_string(),
        device_id: "sim-device-4".to_string(),
        operation: "transfer".to_string(),
        payload: None,
        experiment: Some(2),
        attempt: Some(1_757_000_000_000),
        policy: None,
    }])
    .expect("a queue assignment serializes")
}

/// One POST through the whole router, as a device makes it.
async fn post(app: Router, uri: &str, body: String) -> StatusCode {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body))
        .expect("a well-formed request");
    app.oneshot(request).await.expect("the router answers").status()
}

const DEVICE: &str = r#"{"device_id":"sim-device-4"}"#;
const REFUSAL: &str = r#"{"device_id":"sim-device-4","reason":"gripper jammed"}"#;

/// The measured failure, at the endpoint that was measured.
#[tokio::test]
async fn a_completion_for_a_task_that_was_never_assigned_is_refused() {
    let state = state();
    let app = create_router(state.clone());

    let status = post(app, "/tasks/s147-probe-1/complete", DEVICE.to_string()).await;

    assert_eq!(status, StatusCode::NOT_FOUND, "an invented id was recorded");
    assert!(
        state.task_handler.get_task_status("s147-probe-1").await.is_none(),
        "the completion transition ran, so it stamped the archive too"
    );
}

/// `/fail` mints a row through `set_task_failed`, so it needs the same guard or the invented id
/// simply arrives by the other door.
#[tokio::test]
async fn a_failure_for_a_task_that_was_never_assigned_is_refused() {
    let state = state();
    let app = create_router(state.clone());

    let status = post(app, "/tasks/s147-probe-2/fail", REFUSAL.to_string()).await;

    assert_eq!(status, StatusCode::NOT_FOUND, "an invented id was recorded");
    assert!(
        state.task_handler.get_task_status("s147-probe-2").await.is_none(),
        "the failure transition ran, so it stamped the archive too"
    );
}

/// The positive control, and the only thing that keeps the guard from being a way to break the
/// fleet: a task the server queued completes exactly as before, under the workflow the
/// SUBMISSION named — which is what a stamps row has to join on.
#[tokio::test]
async fn a_completion_for_an_assigned_task_is_recorded_under_the_submitted_workflow() {
    let state = state();
    let submitted = post(
        create_router(state.clone()),
        "/tasks/submit/batch",
        assignment("simtile-greedy-7-op1"),
    )
    .await;
    assert_eq!(submitted, StatusCode::ACCEPTED, "{submitted}");

    let uri = "/tasks/simtile-greedy-7-op1/complete";
    let status = post(create_router(state.clone()), uri, DEVICE.to_string()).await;

    assert_eq!(status, StatusCode::OK, "an assigned task must still be reportable");
    let recorded = state
        .task_handler
        .get_task_status("simtile-greedy-7-op1")
        .await
        .expect("the completion was recorded");
    assert_eq!(recorded.workflow_id, "simtile-greedy-7");
}

/// The archive property the ticket asks for, in the small: run a mixed batch and every id that
/// left a status row is one that was submitted. Both halves matter — a guard that refused
/// everything would satisfy the first assertion alone.
#[tokio::test]
async fn every_recorded_task_is_one_that_was_submitted() {
    let state = state();
    let submitted = ["simtile-greedy-7-op1", "simtile-greedy-7-op2"];
    for task_id in submitted {
        post(create_router(state.clone()), "/tasks/submit/batch", assignment(task_id)).await;
    }

    for task_id in ["simtile-greedy-7-op1", "s147-probe-3", "simtile-greedy-7-op2"] {
        let uri = format!("/tasks/{task_id}/complete");
        post(create_router(state.clone()), &uri, DEVICE.to_string()).await;
    }

    for task_id in submitted {
        assert!(
            state.task_handler.get_task_status(task_id).await.is_some(),
            "{task_id} was submitted and completed and left no row"
        );
    }
    assert!(
        state.task_handler.get_task_status("s147-probe-3").await.is_none(),
        "an id nobody submitted left a row among the ones that were"
    );
}
