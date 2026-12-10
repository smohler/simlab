//! Task router, shared `AppState`, and the health/status read endpoints.
//! The submit, poll and callback handlers live in the sibling modules `submit.rs`,
//! `poll.rs`, `callbacks.rs` and `failures.rs`.
//!
//! Every route here has a caller in the running fleet: the host submits batches and polls
//! status (`crates/engine/src/transport/cloud/http.rs`), devices poll and report, the probes read
//! `/health`. `POST /tasks` (the orchestrator push path), `POST /tasks/submit`, `GET
//! /tasks/failed`, `/admin/dlq`, `/admin/dlq/:id/replay` and `/metrics` had none and were
//! deleted, with the retry handler, dead-letter queue, orchestrator callback and the
//! `Metrics` counters only they read.

use crate::coordinator::{ServerTaskQueue, TaskHandler};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use std::sync::Arc;

use super::callbacks::mark_task_complete;
use super::failures::mark_task_failed;
use super::poll::poll_for_task;
use super::submit::submit_task_batch;

#[derive(Clone)]
pub struct AppState {
    pub task_handler: Arc<TaskHandler>,
    pub task_queue: Arc<ServerTaskQueue>,
}

pub fn create_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_check))
        // S-181: the same submission, a LIST at a time. A separate path rather than a body
        // that could be either, so a host too old to batch keeps its 202 and a host too new
        // for the fleet gets a 404 instead of a task quietly dropped.
        .route("/tasks/submit/batch", post(submit_task_batch))
        .route("/tasks/poll", get(poll_for_task))
        .route("/tasks/:id/complete", post(mark_task_complete))
        .route("/tasks/:id/fail", post(mark_task_failed))
        .route("/tasks/:id/status", get(get_task_status))
        .with_state(state)
}

async fn health_check() -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "status": "healthy",
            "service": "server"
        })),
    )
}

async fn get_task_status(
    State(state): State<AppState>,
    Path(task_id): Path<String>,
) -> impl IntoResponse {
    match state.task_handler.get_task_status(&task_id).await {
        Some(status) => (StatusCode::OK, Json(serde_json::json!(status))).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error": "Task not found",
                "task_id": task_id
            })),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coordinator::{ClientManager, TaskHandler};
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use shared::state_db::InMemoryStateDatabase;
    use std::sync::Arc;
    use tower::util::ServiceExt;

    pub(super) fn create_test_state() -> AppState {
        let client_manager = Arc::new(ClientManager::new(Arc::new(InMemoryStateDatabase::new())));
        AppState {
            task_handler: Arc::new(TaskHandler::new(client_manager)),
            task_queue: Arc::new(ServerTaskQueue::new()),
        }
    }

    /// One task of a batch, addressed to `device`.
    fn queued(id: &str, device: &str) -> shared::task_queue::TaskAssignment {
        shared::task_queue::TaskAssignment {
            task_id: id.to_string(),
            workflow_id: "wf-1".to_string(),
            device_id: device.to_string(),
            operation: "read".to_string(),
            payload: None,
            experiment: Some(0),
            attempt: Some(1),
            policy: None,
        }
    }

    /// S-181: a LIST is accepted at one path, and every task in it reaches the device queue
    /// it names. Two devices rather than one, because the depth is per device and a batch
    /// that queued everything under the first task's device would still answer 202.
    #[tokio::test]
    async fn a_batch_queues_every_task_it_carries() {
        let state = create_test_state();
        let batch = vec![queued("t-1", "sim-device-1"), queued("t-2", "sim-device-2")];
        let body = serde_json::to_vec(&batch).expect("json");

        let response = create_router(state.clone())
            .oneshot(post_json("/tasks/submit/batch", body))
            .await
            .expect("the route exists");

        assert_eq!(response.status(), StatusCode::ACCEPTED);
        for device in ["sim-device-1", "sim-device-2"] {
            let depth = state.task_queue.get_queue_depth(device).await;
            assert_eq!(depth, 1, "{device} holds {depth} of the batch's 2 tasks");
        }
    }

    fn post_json(path: &str, body: Vec<u8>) -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri(path)
            .header("content-type", "application/json")
            .body(Body::from(body))
            .expect("request")
    }

    #[tokio::test]
    async fn test_health_check() {
        let state = create_test_state();
        let app = create_router(state);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }
}
