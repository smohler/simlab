use shared::task_queue::in_memory::InMemoryTaskQueue;
use shared::task_queue::{TaskAssignment, TaskQueue, TaskStatus};
use std::sync::Arc;
use tracing::{debug, info};

/// Server-side task queue manager
///
/// Wraps InMemoryTaskQueue to provide server-specific functionality for
/// managing per-device task assignment and status tracking.
///
/// S-147 removed the `task_to_workflow` map and its `get_workflow_id`. It was written by
/// `submit_task` and read by exactly one thing — the callback path, filling in a workflow id and
/// substituting `"unknown"` when the task was not in it. The task-status table answers the same
/// question for BOTH assignment paths (`TaskHandler::assigned_workflow`), so this queue no longer
/// carries a per-task record only the QUEUE path ever wrote.
pub struct ServerTaskQueue {
    queue: Arc<InMemoryTaskQueue>,
}

impl ServerTaskQueue {
    pub fn new() -> Self {
        Self {
            queue: Arc::new(InMemoryTaskQueue::new()),
        }
    }

    /// Submit a task for a specific device
    /// Called by orchestrator when submitting work
    pub async fn submit_task(&self, assignment: TaskAssignment) -> Result<(), String> {
        info!(
            "Submitting task {} for device {} (workflow {})",
            assignment.task_id, assignment.device_id, assignment.workflow_id
        );

        self.queue
            .submit_task(assignment)
            .await
            .map_err(|e| e.to_string())
    }

    /// Poll for next task assigned to a device
    /// Called by device when polling for work
    pub async fn poll_task(&self, device_id: &str) -> Result<Option<TaskAssignment>, String> {
        debug!("Device {} polling for tasks", device_id);

        self.queue
            .poll_task(device_id)
            .await
            .map_err(|e| e.to_string())
    }

    /// Report task status from device
    /// Called when device completes/fails a task
    pub async fn report_status(&self, status: TaskStatus) -> Result<(), String> {
        info!("Status report: {}", status);

        self.queue
            .report_status(status)
            .await
            .map_err(|e| e.to_string())
    }

    /// Get queue depth for a specific device
    pub async fn get_queue_depth(&self, device_id: &str) -> usize {
        self.queue.get_queue_depth(device_id).await
    }
}

impl Default for ServerTaskQueue {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_submit_and_poll() {
        let queue = ServerTaskQueue::new();

        let task = TaskAssignment {
            task_id: "task1".to_string(),
            workflow_id: "workflow1".to_string(),
            device_id: "device1".to_string(),
            operation: "transfer".to_string(),
            payload: None,
            experiment: None,
            attempt: None,
            policy: None,
        };

        // Submit task
        queue.submit_task(task.clone()).await.unwrap();

        // Poll for task
        let polled = queue.poll_task("device1").await.unwrap();
        assert!(polled.is_some());
        assert_eq!(polled.unwrap().task_id, "task1");

        // Poll again - should be empty
        let polled2 = queue.poll_task("device1").await.unwrap();
        assert!(polled2.is_none());
    }
}
