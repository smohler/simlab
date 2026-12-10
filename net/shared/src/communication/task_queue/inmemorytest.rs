// Moved out of `shared/src/task_queue/in_memory.rs` (its inline `mod tests`) to
// bring that file under the 250-line limit. Behavior-preserving: all 12
// assertions are carried over verbatim. Two mechanical changes: the repeated
// `TaskAssignment`/`TaskStatus` literals are now built by the `assignment` and
// `success` helpers, and the backpressure test shares one queue through an
// `Arc` instead of hand-copying every field into a struct literal (the struct
// literal cloned the same `Arc` fields, so the shared state is identical).

use crate::task_queue::in_memory::InMemoryTaskQueue;
use crate::task_queue::{Result, TaskAssignment, TaskQueue, TaskQueueError, TaskStatus};
use std::sync::Arc;
use tokio::task::JoinHandle;

/// Build a `transfer` task assignment.
fn assignment(task_id: &str, workflow_id: &str, device_id: &str) -> TaskAssignment {
    TaskAssignment {
        task_id: task_id.to_string(),
        workflow_id: workflow_id.to_string(),
        device_id: device_id.to_string(),
        operation: "transfer".to_string(),
        payload: None,
        experiment: None,
        attempt: None,
        policy: None,
    }
}

/// Build a success status for a task/device pair.
fn success(task_id: &str, device_id: &str) -> TaskStatus {
    TaskStatus::Success {
        task_id: task_id.to_string(),
        device_id: device_id.to_string(),
    }
}

/// Spawn `count` concurrent `report_status` calls against a shared queue.
fn spawn_reports(queue: &Arc<InMemoryTaskQueue>, count: usize) -> Vec<JoinHandle<Result<()>>> {
    (0..count)
        .map(|i| {
            let queue = queue.clone();
            let status = success(&format!("task{}", i), "device1");
            tokio::spawn(async move { queue.report_status(status).await })
        })
        .collect()
}

/// Count successes vs `QueueFull` failures; any other error is a test failure.
async fn tally(handles: Vec<JoinHandle<Result<()>>>) -> (usize, usize) {
    let (mut ok, mut full) = (0, 0);
    for handle in handles {
        match handle.await.unwrap() {
            Ok(_) => ok += 1,
            Err(TaskQueueError::QueueFull) => full += 1,
            Err(e) => panic!("Unexpected error: {:?}", e),
        }
    }
    (ok, full)
}

#[tokio::test]
async fn test_submit_and_poll() {
    let queue = InMemoryTaskQueue::new();
    let task = assignment("task1", "workflow1", "device1");

    queue.submit_task(task.clone()).await.unwrap();

    let polled = queue.poll_task("device1").await.unwrap();
    assert!(polled.is_some());
    assert_eq!(polled.unwrap().task_id, "task1");

    // Poll again (should be empty)
    let polled2 = queue.poll_task("device1").await.unwrap();
    assert!(polled2.is_none());
}

#[tokio::test]
async fn test_status_reporting() {
    let queue = InMemoryTaskQueue::new();
    let mut rx = queue.status_receiver().await.unwrap();

    let status = success("task1", "device1");
    queue.report_status(status.clone()).await.unwrap();

    let received = rx.recv().await.unwrap();
    assert_eq!(received, status);
}

#[tokio::test]
async fn test_multiple_devices() {
    let queue = InMemoryTaskQueue::new();
    for i in 1..=3 {
        let task = assignment(&format!("task{}", i), "workflow1", &format!("device{}", i));
        queue.submit_task(task).await.unwrap();
    }

    // Each device should get its own task
    for i in 1..=3 {
        let task = queue.poll_task(&format!("device{}", i)).await.unwrap();
        assert!(task.is_some());
        assert_eq!(task.unwrap().task_id, format!("task{}", i));
    }
}

#[tokio::test]
async fn test_bounded_queue_backpressure() {
    let queue = Arc::new(InMemoryTaskQueue::new());
    // Don't drain receiver - let it fill up
    let _rx = queue.status_receiver().await.unwrap();

    // Submit 2000 status updates rapidly without draining. This should fill the
    // 1000-capacity channel and trigger backpressure.
    let (success_count, failure_count) = tally(spawn_reports(&queue, 2000)).await;

    assert!(failure_count > 0, "Expected QueueFull errors, got 0");
    assert!(
        failure_count <= 1000,
        "Too many failures: {}",
        failure_count
    );
    let total = success_count + failure_count;
    assert_eq!(total, 2000, "Should account for all 2000 submissions");
}

#[tokio::test]
async fn test_server_logging_format() {
    // Initialize tracing for this test with more inclusive filter
    let _ = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .try_init();
    let queue = InMemoryTaskQueue::new();
    let device = "logging-test-device";

    // Submit produces a [SERVER] log with the 📦 icon, poll the ➡️ icon, an
    // empty poll the 📭 icon at DEBUG, and report_status the 📞 icon. Capturing
    // the output would need a subscriber; this asserts the code paths work.
    let task = assignment("logging-test-task", "logging-test-workflow", device);
    queue.submit_task(task.clone()).await.unwrap();
    assert!(queue.poll_task(device).await.unwrap().is_some());
    assert!(queue.poll_task(device).await.unwrap().is_none());
    assert!(queue.poll_task("another-device").await.unwrap().is_none());
    queue
        .report_status(success("logging-test-task", device))
        .await
        .unwrap();
}

/// S-145: an UNSUBSCRIBED queue must accept more statuses than the channel holds. The fleets
/// that exposed this set `SKIP_ORCHESTRATOR=1` and so never subscribe at all; the 1000-slot
/// buffer filled and every later completion stalled five seconds and then 500'd `QueueFull`,
/// which the device read as "the task did not finish".
///
/// 1200 > the 1000 capacity is the whole test — at 999 the broken version passes too.
#[tokio::test]
async fn an_unsubscribed_queue_accepts_more_statuses_than_the_channel_holds() {
    let queue = Arc::new(InMemoryTaskQueue::new());

    let (ok, full) = tally(spawn_reports(&queue, 1200)).await;

    assert_eq!(full, 0, "an unsubscribed queue claimed backpressure on {full} of 1200");
    assert_eq!(ok, 1200, "a status was lost by an unsubscribed queue");
}
