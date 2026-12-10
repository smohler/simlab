use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::fmt;

pub mod in_memory;
mod inmemorylog;
mod inmemorytrack;

#[cfg(test)]
mod inmemorytest;
#[cfg(test)]
mod inmemorytracktest;

/// Task assignment for a device
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskAssignment {
    pub task_id: String,
    pub workflow_id: String,
    pub device_id: String,
    pub operation: String,
    pub payload: Option<String>,
    /// Which of the submitter's experiments this operation belongs to (S-102c).
    /// `workflow_id` is one per RUN (`simtile-<seed>`), so without this a stamps row
    /// cannot be attributed to an experiment and only resource-centric metrics are
    /// reconstructible. `serde(default)` because an existing poster — the fleet
    /// scripts, the device tests — does not send it, and a missing field must not
    /// make the queue reject the task.
    #[serde(default)]
    pub experiment: Option<usize>,
    /// WHICH RUN of this workflow submitted the task (S-138), as the submitter's own epoch
    /// milliseconds at the moment its transport was constructed.
    ///
    /// The run boundary the queue could not otherwise have. `task_id` is
    /// `<workflow_id>-op<n>` where `n` is a per-run counter from 0 and `workflow_id` is
    /// `simtile-<scheduler>-<seed>`, so a second run of the same config mints BYTE-IDENTICAL
    /// task ids — while this container is long-lived and sees only individual submissions,
    /// with no notion of where one run ends. Carried per task rather than announced as a
    /// boundary message because that makes every row self-describing: no submit ordering,
    /// no session, nothing to miss if a run dies mid-way.
    ///
    /// Monotone, so the LATEST run is `MAX(attempt)` and a read needs no value passed to it.
    /// `serde(default)` for `experiment`'s reason exactly — the fleet scripts and the device
    /// tests post neither, and a missing field must not make the queue reject the task. A
    /// task that arrives without one lands on the attempt already stored for its id
    /// (`stamping::UPSERT_STAMP`), which is what keeps those posters working unchanged.
    #[serde(default)]
    pub attempt: Option<i64>,
    /// WHICH SCHEDULING POLICY ordered this task (S-157), by the host registry's name for it
    /// (`random`, `edf`, ...). Per task rather than per run because a running fleet can be
    /// switched from one policy to another: `workflow_id` names the policy the fleet was
    /// DEPLOYED for and cannot change mid-run, so without this column a switched run's rows
    /// all claim the deployed one and the run is attributable to neither.
    ///
    /// `serde(default)` on the terms of the two above — the fleet scripts and the device tests
    /// post no policy, and a missing field must not make the queue reject the task.
    #[serde(default)]
    pub policy: Option<String>,
}

/// Task execution status
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TaskStatus {
    Success {
        task_id: String,
        device_id: String,
    },
    Failed {
        task_id: String,
        device_id: String,
        reason: String,
    },
    Timeout {
        task_id: String,
        device_id: String,
    },
    Disconnected {
        task_id: String,
        device_id: String,
    },
}

impl TaskStatus {
    pub fn task_id(&self) -> &str {
        match self {
            TaskStatus::Success { task_id, .. } => task_id,
            TaskStatus::Failed { task_id, .. } => task_id,
            TaskStatus::Timeout { task_id, .. } => task_id,
            TaskStatus::Disconnected { task_id, .. } => task_id,
        }
    }

    pub fn device_id(&self) -> &str {
        match self {
            TaskStatus::Success { device_id, .. } => device_id,
            TaskStatus::Failed { device_id, .. } => device_id,
            TaskStatus::Timeout { device_id, .. } => device_id,
            TaskStatus::Disconnected { device_id, .. } => device_id,
        }
    }

    pub fn is_success(&self) -> bool {
        matches!(self, TaskStatus::Success { .. })
    }

    pub fn status_type(&self) -> &str {
        match self {
            TaskStatus::Success { .. } => "success",
            TaskStatus::Failed { .. } => "failed",
            TaskStatus::Timeout { .. } => "timeout",
            TaskStatus::Disconnected { .. } => "disconnected",
        }
    }
}

impl fmt::Display for TaskStatus {
    /// Renders as `<icon> <task_id> on <device_id> <outcome>`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (icon, outcome) = match self {
            TaskStatus::Success { .. } => ("✓", "completed".to_string()),
            TaskStatus::Failed { reason, .. } => ("✗", format!("failed: {}", reason)),
            TaskStatus::Timeout { .. } => ("⏱", "timed out".to_string()),
            TaskStatus::Disconnected { .. } => ("⚠", "disconnected".to_string()),
        };
        let (task_id, device_id) = (self.task_id(), self.device_id());
        write!(f, "{} {} on {} {}", icon, task_id, device_id, outcome)
    }
}

/// Error type for task queue operations
#[derive(Debug)]
pub enum TaskQueueError {
    DeviceNotFound(String),
    TaskNotFound(String),
    QueueFull,
    Disconnected,
    Other(String),
}

impl fmt::Display for TaskQueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TaskQueueError::DeviceNotFound(id) => write!(f, "Device not found: {}", id),
            TaskQueueError::TaskNotFound(id) => write!(f, "Task not found: {}", id),
            TaskQueueError::QueueFull => write!(f, "Task queue is full"),
            TaskQueueError::Disconnected => write!(f, "Queue disconnected"),
            TaskQueueError::Other(msg) => write!(f, "Task queue error: {}", msg),
        }
    }
}

impl std::error::Error for TaskQueueError {}

pub type Result<T> = std::result::Result<T, TaskQueueError>;

/// Trait for task assignment and status reporting
///
/// Implementations: InMemoryTaskQueue (local fast), HttpTaskQueue (distributed)
#[async_trait]
pub trait TaskQueue: Send + Sync {
    /// Submit a task assignment for a specific device
    async fn submit_task(&self, assignment: TaskAssignment) -> Result<()>;

    /// Poll for the next task assigned to this device
    /// Returns None if no tasks available
    async fn poll_task(&self, device_id: &str) -> Result<Option<TaskAssignment>>;

    /// Report task execution status
    async fn report_status(&self, status: TaskStatus) -> Result<()>;

    /// Listen for task status updates (blocking stream)
    /// Returns a channel/stream that yields status updates
    async fn status_receiver(&self) -> Result<tokio::sync::mpsc::Receiver<TaskStatus>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_display() {
        let err = TaskQueueError::DeviceNotFound("dev1".to_string());
        assert_eq!(err.to_string(), "Device not found: dev1");

        let err = TaskQueueError::TaskNotFound("task1".to_string());
        assert_eq!(err.to_string(), "Task not found: task1");

        let err = TaskQueueError::QueueFull;
        assert_eq!(err.to_string(), "Task queue is full");

        let err = TaskQueueError::Disconnected;
        assert_eq!(err.to_string(), "Queue disconnected");

        let err = TaskQueueError::Other("custom".to_string());
        assert_eq!(err.to_string(), "Task queue error: custom");
    }
}
