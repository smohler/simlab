//! Device polling endpoint (`GET /tasks/poll`), moved out of
//! `server/src/api/routes/tasks.rs`.
//! Behavior-preserving: route paths, methods, handler bodies, status codes and
//! error messages unchanged.
//!
//! One addition since (S-88): handing a task to a device also marks it `running` in
//! the status table `GET /tasks/{id}/status` reads. The queue path had no writer for
//! that table at all — only `POST /tasks`, the push path, did — so a queue task was
//! invisible to anything asking about it. And this is the RIGHT stamp: the device
//! taking the task is when work starts, which is what makes `completed_at -
//! started_at` a duration instead of zero (see `coordinator::status`).

use super::tasks::AppState;
use crate::logging::{SERVICE, TASK_ASSIGNED};
use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(super) struct PollQuery {
    device_id: String,
}

fn handle_task_assigned(
    device_id: &str,
    task: shared::task_queue::TaskAssignment,
    queue_depth: usize,
) -> (StatusCode, Json<serde_json::Value>) {
    tracing::info!(
        service = SERVICE,
        device_id = %device_id,
        task_id = %task.task_id,
        workflow_id = %task.workflow_id,
        queue_depth = queue_depth,
        "{} [{}] Task assigned to device: {} (depth: {})",
        TASK_ASSIGNED, SERVICE, task.task_id, queue_depth
    );
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "status": "task_assigned",
            "task": task
        })),
    )
}

fn handle_no_tasks(device_id: &str, queue_depth: usize) -> (StatusCode, Json<serde_json::Value>) {
    tracing::debug!(
        service = SERVICE,
        device_id = %device_id,
        queue_depth = queue_depth,
        "[{}] Device polling: no tasks available (depth: {})", SERVICE, queue_depth
    );
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "status": "no_tasks"
        })),
    )
}

fn handle_poll_error(device_id: &str, error: String) -> (StatusCode, Json<serde_json::Value>) {
    tracing::error!(
        service = SERVICE,
        device_id = %device_id,
        error = %error,
        "[{}] Error polling for task: {}", SERVICE, error
    );
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(serde_json::json!({
            "status": "error", "message": error
        })),
    )
}

/// The two records a hand-off owes, split out of `poll_for_task` to keep it inside the
/// 16-line limit. Behavior-preserving: same calls, same order, same arguments.
///
/// The order is load-bearing (S-156). Both awaits finish before the response is built, so
/// the device's own `PROCESSING` report cannot arrive before the server's `RECEIVING` — the
/// device is the only other writer of that row.
async fn record_hand_off(
    state: &AppState,
    device_id: &str,
    task: &shared::task_queue::TaskAssignment,
) {
    state.task_handler.hand_off(device_id, &task.task_id).await;
    state
        .task_handler
        .set_task_running(
            task.task_id.clone(),
            task.workflow_id.clone(),
            Some(device_id.to_string()),
            Some(task.operation.clone()),
            task.experiment,
        )
        .await;
}

/// Device polls for next assigned task. The span is DEBUG (S-176): `init_logging` sets
/// `FmtSpan::CLOSE`, so at INFO it wrote one `close time.busy=…` line per poll — 692 of the
/// queue's remaining 1 188 archived lines, and the one per-poll source `tower_http=warn` cannot
/// reach. `handle_task_assigned`'s `info!` is an event, not the span, and still prints.
#[tracing::instrument(
    level = "debug",
    skip(state),
    fields(
        device_id = %params.device_id,
        otel.kind = "server"
    )
)]
pub(super) async fn poll_for_task(
    Query(params): Query<PollQuery>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let queue_depth = state.task_queue.get_queue_depth(&params.device_id).await;

    match state.task_queue.poll_task(&params.device_id).await {
        Ok(Some(task)) => {
            record_hand_off(&state, &params.device_id, &task).await;
            handle_task_assigned(&params.device_id, task, queue_depth)
        }
        Ok(None) => handle_no_tasks(&params.device_id, queue_depth),
        Err(e) => handle_poll_error(&params.device_id, e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_no_tasks_response_shape() {
        let (status, Json(body)) = handle_no_tasks("device-1", 0);

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["status"], "no_tasks");
    }

    #[test]
    fn test_poll_error_response_shape() {
        let (status, Json(body)) = handle_poll_error("device-1", "boom".to_string());

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body["message"], "boom");
    }
}
