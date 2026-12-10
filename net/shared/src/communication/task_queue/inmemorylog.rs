// Moved out of `shared/src/task_queue/in_memory.rs` to bring that file under
// the 250-line limit: the `SERVER` log constants, the `QueueMetrics` counters
// and every `tracing` call site now live here. Behavior-preserving — each
// `info!`/`debug!`/`warn!` keeps its original level, fields, message and icon;
// the only change is that these are free functions instead of
// `InMemoryTaskQueue` methods (none of them ever read `self`).

use super::{TaskAssignment, TaskStatus};
use tracing::{debug, info, warn};

// Server logging constants
pub(super) const SERVICE: &str = "SERVER";
const TASK_QUEUED: &str = "📦";
const TASK_ASSIGNED: &str = "➡️";
const CALLBACK_RECEIVED: &str = "📞";
const QUEUE_DEPTH: &str = "📊";
const QUEUE_EMPTY: &str = "📭";

/// Queue depth above which a backlog is reported
const BACKLOG_THRESHOLD: usize = 100;

/// Queue metrics for observability
#[derive(Debug, Default, Clone)]
pub(super) struct QueueMetrics {
    pub(super) total_submitted: u64,
    pub(super) total_completed: u64,
    pub(super) total_polls: u64,
    pub(super) empty_polls: u64,
}

/// Emit the aggregate queue statistics line
pub(super) fn stats(metrics: &QueueMetrics) {
    info!(
        service = SERVICE,
        total_submitted = metrics.total_submitted,
        total_completed = metrics.total_completed,
        total_polls = metrics.total_polls,
        empty_polls = metrics.empty_polls,
        "{} [{}] Queue statistics",
        QUEUE_DEPTH,
        SERVICE
    );
}

/// Emit the task-submitted line
pub(super) fn submitted(assignment: &TaskAssignment, depth: usize) {
    info!(
        service = SERVICE,
        task_id = %assignment.task_id,
        workflow_id = %assignment.workflow_id,
        device_id = %assignment.device_id,
        operation = %assignment.operation,
        queue_depth = depth,
        "{} [{}] Task submitted",
        TASK_QUEUED,
        SERVICE
    );
}

/// Emit the status-reported line
pub(super) fn status(task_id: &str, device_id: &str, status: &TaskStatus, time_in_queue_ms: u128) {
    info!(
        service = SERVICE,
        task_id = %task_id,
        device_id = %device_id,
        status = %status,
        time_in_queue_ms = time_in_queue_ms,
        "{} [{}] Status reported",
        CALLBACK_RECEIVED,
        SERVICE
    );
}

/// Emit the successful-poll line
pub(super) fn task_polled(device_id: &str, task: &TaskAssignment, depth: usize) {
    info!(
        service = SERVICE,
        device_id = device_id,
        task_id = %task.task_id,
        workflow_id = %task.workflow_id,
        queue_depth = depth,
        "{} [{}] Device polled (task assigned)",
        TASK_ASSIGNED,
        SERVICE
    );
}

/// Emit the empty-poll line (DEBUG level)
pub(super) fn empty_poll(device_id: &str) {
    debug!(
        service = SERVICE,
        device_id = device_id,
        queue_depth = 0,
        "{} [{}] Device polled (no tasks)",
        QUEUE_EMPTY,
        SERVICE
    );
}

/// Warn when a device queue has built up a backlog
pub(super) fn queue_health(device_id: &str, depth: usize) {
    if depth > BACKLOG_THRESHOLD {
        warn!(
            device_id = device_id,
            queue_depth = depth,
            "Queue backlog detected"
        );
    }
}

/// Warn about a task that has been sitting in the queue too long
pub(super) fn stuck_task(task_id: &str, workflow_id: &str, age_secs: u64) {
    warn!(
        task_id = task_id,
        workflow_id = workflow_id,
        age_secs = age_secs,
        "Task stuck in queue"
    );
}
