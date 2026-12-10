//! Task failure callback endpoint (`POST /tasks/:id/fail`), moved out of
//! `server/src/api/routes/callbacks.rs` (which had in turn taken it from
//! `tasks.rs`) to keep both files under the file-length limit.
//! The two replies it shares with `/complete` live in `callbacks.rs`. A failure is recorded
//! and nothing more: retrying it is the host's decision (`engine/core/failure.rs`).

use super::callbacks::{recorded_response, unassigned_response};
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
pub(super) struct FailTaskRequest {
    device_id: String,
    reason: String,
}

fn log_failure_received(task_id: &str, device_id: &str, workflow_id: &str, reason: &str) {
    tracing::info!(
        service = SERVICE,
        task_id = %task_id,
        device_id = %device_id,
        workflow_id = %workflow_id,
        reason = %reason,
        "{} [{}] Callback received: task failed ({})",
        CALLBACK_RECEIVED, SERVICE, reason
    );
}

fn log_failure_processed(
    task_id: &str,
    device_id: &str,
    workflow_id: &str,
    reason: &str,
    latency_ms: u128,
) {
    tracing::info!(
        service = SERVICE,
        task_id = %task_id,
        device_id = %device_id,
        workflow_id = %workflow_id,
        latency_ms = latency_ms,
        reason = %reason,
        "{} [{}] Callback processed: task failed ({}ms)",
        CALLBACK_RECEIVED, SERVICE, latency_ms
    );
}

fn handle_failure_error(
    task_id: &str,
    device_id: &str,
    error: String,
) -> (StatusCode, Json<serde_json::Value>) {
    tracing::error!(
        service = SERVICE,
        task_id = %task_id,
        device_id = %device_id,
        error = %error,
        "[{}] Error recording failure: {}", SERVICE, error
    );
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(serde_json::json!({
            "status": "error", "message": error
        })),
    )
}

/// S-88, symmetric with `callbacks::process_completion`: a polling host must be able to
/// tell a failed queue task from one still running. Without this it reads `running` until
/// its own timeout and reports the device silent, which is a different diagnosis from the
/// one the device actually gave.
async fn record_failed(state: &AppState, task_id: &str, workflow_id: &str, reason: &str) {
    state
        .task_handler
        .set_task_failed(
            task_id.to_string(),
            workflow_id.to_string(),
            reason.to_string(),
        )
        .await;
}

async fn process_failure(
    state: &AppState,
    task_id: &str,
    device_id: &str,
    workflow_id: &str,
    reason: String,
    start: std::time::Instant,
) -> (StatusCode, Json<serde_json::Value>) {
    let latency_ms = start.elapsed().as_millis();
    log_failure_processed(task_id, device_id, workflow_id, &reason, latency_ms);

    record_failed(state, task_id, workflow_id, &reason).await;
    recorded_response()
}

/// Device reports task failure, for a task this server assigned and no other (S-147). The same
/// guard as `/complete` and for the same reason: `record_failed` above mints a `stamps` row, so
/// without it an invented id lands in the archive through this door instead of that one.
pub(super) async fn mark_task_failed(
    Path(task_id): Path<String>,
    State(state): State<AppState>,
    Json(req): Json<FailTaskRequest>,
) -> impl IntoResponse {
    let start = std::time::Instant::now();
    let FailTaskRequest { device_id, reason } = req;
    let Some(workflow_id) = state.task_handler.assigned_workflow(&task_id).await else {
        return unassigned_response(&task_id, &device_id);
    };
    log_failure_received(&task_id, &device_id, &workflow_id, &reason);

    let status = QueueTaskStatus::Failed {
        task_id: task_id.clone(),
        device_id: device_id.clone(),
        reason: reason.clone(),
    };

    match state.task_queue.report_status(status).await {
        Ok(_) => process_failure(&state, &task_id, &device_id, &workflow_id, reason, start).await,
        Err(e) => handle_failure_error(&task_id, &device_id, e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_failure_error_response_shape() {
        let (status, Json(body)) = handle_failure_error("task-1", "device-1", "boom".to_string());

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body["status"], "error");
    }
}
