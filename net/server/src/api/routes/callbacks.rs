//! Task completion endpoint (`POST /tasks/:id/complete`) and the two replies it shares with
//! `failures.rs`, moved out of `server/src/api/routes/tasks.rs`.
//!
//! The orchestrator callback it used to push after recording (`send_callback_with_retry`,
//! retried and dead-lettered by `recovery::callback_retry`) was deleted: it fired only when
//! `ORCHESTRATOR_URL` was set, and the fleet never sets it. The host polls
//! `GET /tasks/{id}/status` instead.

use super::tasks::AppState;
use crate::logging::{CALLBACK_RECEIVED, SERVICE};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::Deserialize;
use shared::task_queue::TaskStatus as QueueTaskStatus;

#[derive(Deserialize)]
pub(super) struct CompleteTaskRequest {
    device_id: String,
}

/// The answer a task id this server never assigned gets, from `/complete` and from `/fail` both
/// (S-147). 404 because that is the honest report: there is no such task here, exactly as
/// `GET /tasks/{id}/status` already says. Recording it instead put a row in `stamps` that is
/// indistinguishable from work a run really did.
pub(super) fn unassigned_response(
    task_id: &str,
    device_id: &str,
) -> (StatusCode, Json<serde_json::Value>) {
    tracing::warn!(
        service = SERVICE,
        task_id = %task_id,
        device_id = %device_id,
        "[{}] Report refused: task {} was never assigned", SERVICE, task_id
    );
    (
        StatusCode::NOT_FOUND,
        Json(serde_json::json!({
            "status": "unassigned",
            "message": format!("task {task_id} was never assigned by this server")
        })),
    )
}

pub(super) fn recorded_response() -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::OK,
        Json(serde_json::json!({"status": "recorded"})),
    )
}

fn log_completion_received(task_id: &str, device_id: &str, workflow_id: &str) {
    tracing::info!(
        service = SERVICE,
        task_id = %task_id,
        device_id = %device_id,
        workflow_id = %workflow_id,
        "{} [{}] Callback received: task completed",
        CALLBACK_RECEIVED, SERVICE
    );
}

fn log_completion_processed(task_id: &str, device_id: &str, workflow_id: &str, latency_ms: u128) {
    tracing::info!(
        service = SERVICE,
        task_id = %task_id,
        device_id = %device_id,
        workflow_id = %workflow_id,
        latency_ms = latency_ms,
        "{} [{}] Callback processed: task completed ({}ms)",
        CALLBACK_RECEIVED, SERVICE, latency_ms
    );
}

fn handle_completion_error(
    task_id: &str,
    device_id: &str,
    error: String,
) -> (StatusCode, Json<serde_json::Value>) {
    tracing::error!(
        service = SERVICE,
        task_id = %task_id,
        device_id = %device_id,
        error = %error,
        "[{}] Error recording completion: {}", SERVICE, error
    );
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(serde_json::json!({
            "status": "error", "message": error
        })),
    )
}

async fn process_completion(
    state: &AppState,
    task_id: &str,
    device_id: &str,
    workflow_id: &str,
    start: std::time::Instant,
) -> (StatusCode, Json<serde_json::Value>) {
    let latency_ms = start.elapsed().as_millis();
    log_completion_processed(task_id, device_id, workflow_id, latency_ms);

    // S-88: record the terminal state where `GET /tasks/{id}/status` can read it. The host
    // polls (deliberately — an inbound endpoint would put a server in `src/`), and before
    // this it saw a queue task complete in the container and 404 on its status forever.
    state
        .task_handler
        .set_task_completed(task_id.to_string(), workflow_id.to_string())
        .await;
    recorded_response()
}

/// Device reports task completion, for a task this server assigned and no other (S-147): the
/// completion below is what mints the task's `stamps` row, so an id nobody submitted has to be
/// turned away HERE, before `process_completion` runs.
pub(super) async fn mark_task_complete(
    Path(task_id): Path<String>,
    State(state): State<AppState>,
    Json(req): Json<CompleteTaskRequest>,
) -> impl IntoResponse {
    let start = std::time::Instant::now();
    let Some(workflow_id) = state.task_handler.assigned_workflow(&task_id).await else {
        return unassigned_response(&task_id, &req.device_id);
    };
    log_completion_received(&task_id, &req.device_id, &workflow_id);

    let status = QueueTaskStatus::Success {
        task_id: task_id.clone(),
        device_id: req.device_id.clone(),
    };

    match state.task_queue.report_status(status).await {
        Ok(_) => process_completion(&state, &task_id, &req.device_id, &workflow_id, start).await,
        Err(e) => handle_completion_error(&task_id, &req.device_id, e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_completion_error_response_shape() {
        let error = "boom".to_string();
        let (status, Json(body)) = handle_completion_error("task-1", "device-1", error);

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body["message"], "boom");
    }

    /// A refusal is a 404 naming the task, not a 500: the server is not broken and the caller
    /// has not lost work — there was never such a task. `assigned.rs` pins the endpoints.
    #[test]
    fn an_unassigned_report_is_refused_by_name() {
        let (status, Json(body)) = unassigned_response("s147-probe-1", "device-1");

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["status"], "unassigned");
        assert!(
            body["message"].as_str().expect("a message").contains("s147-probe-1"),
            "the refusal must name the id it refused: {body}"
        );
    }
}
