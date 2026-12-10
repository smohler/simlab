use serde::{Deserialize, Serialize};

/// Status of a task in the execution pipeline
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskStatus {
    /// Task received but not yet started
    Pending,
    /// Task currently executing on a device
    Running,
    /// Task completed successfully
    Completed,
    /// Task failed with error
    Failed,
}

/// Result of task execution including status and optional error
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskResult {
    pub task_id: String,
    pub workflow_id: String,
    pub status: TaskStatus,
    pub error: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
}

impl TaskResult {
    pub fn pending(task_id: String, workflow_id: String) -> Self {
        Self {
            task_id,
            workflow_id,
            status: TaskStatus::Pending,
            error: None,
            started_at: None,
            completed_at: None,
        }
    }

    pub fn running(task_id: String, workflow_id: String, started_at: String) -> Self {
        Self {
            task_id,
            workflow_id,
            status: TaskStatus::Running,
            error: None,
            started_at: Some(started_at),
            completed_at: None,
        }
    }

    pub fn completed(
        task_id: String,
        workflow_id: String,
        started_at: String,
        completed_at: String,
    ) -> Self {
        Self {
            task_id,
            workflow_id,
            status: TaskStatus::Completed,
            error: None,
            started_at: Some(started_at),
            completed_at: Some(completed_at),
        }
    }

    pub fn failed(task_id: String, workflow_id: String, error: String) -> Self {
        Self {
            task_id,
            workflow_id,
            status: TaskStatus::Failed,
            error: Some(error),
            started_at: None,
            completed_at: None,
        }
    }
}

/// The durable half of `TaskResult` (S-102a): one row per cloud task, in a store that
/// outlives the containers. Lives beside `TaskResult` because it IS that lifecycle, written
/// out — the fleet fills it in as the task moves, so every field but identity and status is
/// optional and a later, thinner write keeps what it does not carry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stamp {
    pub task_id: String,
    pub workflow_id: String,
    pub device: Option<String>,
    pub op: Option<String>,
    /// Which experiment the operation belonged to (S-102c). `workflow_id` is one per
    /// run, so this is what makes an experiment-centric metric reconstructible.
    #[serde(default)]
    pub experiment: Option<usize>,
    /// WHICH RUN of `workflow_id` this row belongs to (S-138): the submitter's epoch
    /// milliseconds, carried in on `TaskAssignment::attempt`. Two runs of one config mint
    /// identical `task_id`s, so `(task_id, attempt)` is the row's identity and the latest
    /// attempt is the run a read means.
    ///
    /// `None` on a thin write — the running, completed and failed transitions are keyed by
    /// task id and never learn it — which the store reads as "the attempt already stored for
    /// this task", not as attempt 0. Storing 0 there would put a completion on a row no
    /// submission created.
    #[serde(default)]
    pub attempt: Option<i64>,
    /// WHICH POLICY ordered the task (S-157), carried in on `TaskAssignment::policy`. A
    /// running fleet can be switched from one scheduling policy to another, so the run's own
    /// `workflow_id` — `simtile-<deployed policy>-<seed>` — is no longer the answer for every
    /// row, and a run that switched without recording where is attributable to neither policy.
    ///
    /// `None` on a thin write, as `attempt` is: the running, completed and failed transitions
    /// are keyed by task id and never learn it, and the store COALESCEs so they keep what the
    /// submission stored. Also `None` for every row written before this ticket.
    #[serde(default)]
    pub policy: Option<String>,
    pub submitted: Option<String>,
    pub started: Option<String>,
    pub ended: Option<String>,
    pub status: String,
}

impl Stamp {
    /// Identity and status only. Each transition fills the one or two columns it owns.
    pub fn new(task_id: &str, workflow_id: &str, status: TaskStatus) -> Self {
        Self {
            task_id: task_id.to_string(),
            workflow_id: workflow_id.to_string(),
            device: None,
            op: None,
            experiment: None,
            attempt: None,
            policy: None,
            submitted: None,
            started: None,
            ended: None,
            status: status.as_str().to_string(),
        }
    }
}

impl TaskStatus {
    /// The stamped spelling, which is the serde one — `stamps.status` and a `TaskStatus`
    /// JSON body must not disagree about what "completed" is called.
    pub fn as_str(self) -> &'static str {
        match self {
            TaskStatus::Pending => "pending",
            TaskStatus::Running => "running",
            TaskStatus::Completed => "completed",
            TaskStatus::Failed => "failed",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_task_status_serialization() {
        let status = TaskStatus::Running;
        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(json, "\"running\"");

        let deserialized: TaskStatus = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized, TaskStatus::Running);
    }

    #[test]
    fn test_task_result_pending() {
        let result = TaskResult::pending("task-1".to_string(), "workflow-1".to_string());

        assert_eq!(result.status, TaskStatus::Pending);
        assert!(result.error.is_none());
        assert!(result.started_at.is_none());
    }

    #[test]
    fn test_task_result_failed() {
        let result = TaskResult::failed(
            "task-1".to_string(),
            "workflow-1".to_string(),
            "Device timeout".to_string(),
        );

        assert_eq!(result.status, TaskStatus::Failed);
        assert_eq!(result.error.unwrap(), "Device timeout");
    }
}
