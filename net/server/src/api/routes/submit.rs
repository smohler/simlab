//! The task submission endpoint (`POST /tasks/submit/batch`), moved out of
//! `server/src/api/routes/tasks.rs`.
//!
//! The batch path is S-181's: a LIST at a time, because behavior 2's input is a list of
//! experiments and the host was posting one operation per request. The single-task
//! `POST /tasks/submit` and the orchestrator push path `POST /tasks` were deleted: the host
//! posts batches only, and nothing else submits.

use super::tasks::AppState;
use crate::logging::{SERVICE, TASK_QUEUED};
use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};

fn log_task_submission(assignment: &shared::task_queue::TaskAssignment, queue_depth: usize) {
    tracing::info!(
        service = SERVICE,
        task_id = %assignment.task_id,
        device_id = %assignment.device_id,
        workflow_id = %assignment.workflow_id,
        operation = %assignment.operation,
        queue_depth = queue_depth,
        "{} [{}] Task submitted to queue: {} (depth: {})",
        TASK_QUEUED, SERVICE, assignment.task_id, queue_depth
    );
}

fn handle_submit_error(
    assignment: &shared::task_queue::TaskAssignment,
    error: String,
) -> (StatusCode, Json<serde_json::Value>) {
    tracing::error!(
        service = SERVICE,
        task_id = %assignment.task_id,
        device_id = %assignment.device_id,
        error = %error,
        "[{}] Failed to submit task: {}", SERVICE, error
    );
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(serde_json::json!({
            "status": "error",
            "message": error
        })),
    )
}

/// A queued task is PENDING, and the status table has to say so (S-115). A host that
/// polls `GET /tasks/{id}/status` asks before any device does, and with no row that read
/// is a 404 — indistinguishable from an unknown task, which is a wire error. `poll.rs`
/// overwrites this with Running when a device takes the task (S-88).
///
/// This is also the earliest point that knows the device and the operation (S-102b): the
/// host names both when it submits, and the later transitions are keyed by task id alone.
/// The submission is the ONE transition that names the run,
/// because it is the one that creates the run's row — the running, completed and failed
/// transitions are keyed by task id and land on the attempt this write stored.
async fn stamp_pending(state: &AppState, assignment: &shared::task_queue::TaskAssignment) {
    state.task_handler.set_task_pending(crate::coordinator::Submitted {
        task_id: assignment.task_id.clone(),
        workflow_id: assignment.workflow_id.clone(),
        device: Some(assignment.device_id.clone()),
        op: Some(assignment.operation.clone()),
        experiment: assignment.experiment,
        attempt: assignment.attempt,
        policy: assignment.policy.clone(),
    })
    .await;
}

/// One line per REQUEST, above the per-task lines. Without it the queue's log cannot say how
/// many requests carried a run's tasks, which is what S-181's whole claim is measured in — and
/// two tasks of one batch are stamped milliseconds apart (each awaits the store), so a reader
/// cannot infer the boundary from the per-task lines.
fn log_batch(batch: &[shared::task_queue::TaskAssignment]) {
    tracing::info!(
        service = SERVICE,
        tasks = batch.len(),
        "{} [{}] Batch of {} tasks submitted to queue",
        TASK_QUEUED, SERVICE, batch.len()
    );
}

/// One task queued and stamped, or the reason it was not.
async fn queue_one(
    state: &AppState,
    assignment: &shared::task_queue::TaskAssignment,
) -> Result<(), String> {
    let queue_depth = state.task_queue.get_queue_depth(&assignment.device_id).await;
    log_task_submission(assignment, queue_depth);
    state.task_queue.submit_task(assignment.clone()).await?;
    stamp_pending(state, assignment).await;
    Ok(())
}

/// A whole round of tasks in ONE request (S-181). Behavior 2's input is a LIST, and the host
/// was submitting one operation per POST, so the list never existed on the wire — the queue
/// could not have selected against the lab's resources if it wanted to.
///
/// Queued in order, because order IS the schedule: the per-device queue is a `Vec` pushed at
/// submit and read at index 0 on poll, so the host's ranking survives only if this loop is
/// sequential. The first failure answers for the whole request: a partially queued round
/// leaves the host polling for tasks nothing holds.
pub(super) async fn submit_task_batch(
    State(state): State<AppState>,
    Json(batch): Json<Vec<shared::task_queue::TaskAssignment>>,
) -> impl IntoResponse {
    log_batch(&batch);
    for assignment in &batch {
        if let Err(e) = queue_one(&state, assignment).await {
            return handle_submit_error(assignment, e).into_response();
        }
    }
    let queued = batch.len();
    (StatusCode::ACCEPTED, Json(serde_json::json!({ "status": "accepted", "queued": queued })))
        .into_response()
}
