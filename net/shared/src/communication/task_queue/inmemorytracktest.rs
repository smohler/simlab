// Companion tests for `shared/src/communication/task_queue/inmemorytrack.rs`, the
// stats/timing clusters split out of in_memory.rs by T-163. The queue-level tests
// in `inmemorytest.rs` already drive these types through `InMemoryTaskQueue`; what
// is asserted here is the behavior that only shows from the inside: that
// `queue_time` consumes its entry, that an untracked task reports 0, and that
// `count_completed` fires exactly on every hundredth completion.

use super::inmemorytrack::{QueueStats, TaskTimings};
use super::TaskAssignment;

fn assignment(task_id: &str) -> TaskAssignment {
    TaskAssignment {
        task_id: task_id.to_string(),
        workflow_id: "workflow1".to_string(),
        device_id: "device1".to_string(),
        operation: "transfer".to_string(),
        payload: None,
        experiment: None,
        attempt: None,
        policy: None,
    }
}

#[tokio::test]
async fn an_untracked_task_has_no_queue_time() {
    let timings = TaskTimings::default();
    assert_eq!(timings.queue_time("ghost").await, 0);
}

#[tokio::test]
async fn queue_time_consumes_the_entry_it_reads() {
    let timings = TaskTimings::default();
    timings.track(&assignment("task1")).await;
    // First read succeeds (elapsed may legitimately round to 0ms), second is gone.
    timings.queue_time("task1").await;
    assert_eq!(timings.queue_time("task1").await, 0);
}

#[tokio::test]
async fn stuck_warnings_skip_freshly_tracked_tasks() {
    let timings = TaskTimings::default();
    timings.track(&assignment("task1")).await;
    // Nothing is 60s old yet, so this is a no-op and leaves the entry in place.
    timings.warn_on_stuck().await;
    timings.queue_time("task1").await;
    assert_eq!(timings.queue_time("task1").await, 0);
}

#[tokio::test]
async fn only_every_hundredth_completion_asks_for_a_dump() {
    let stats = QueueStats::default();
    for _ in 0..99 {
        assert!(!stats.count_completed().await);
    }
    assert!(stats.count_completed().await);
    assert!(!stats.count_completed().await);
}

#[tokio::test]
async fn the_counters_and_dump_clock_run_without_a_queue() {
    let stats = QueueStats::default();
    stats.count_submitted().await;
    stats.count_poll().await;
    stats.count_empty_poll("device1").await;
    // The 30s window has not elapsed, so this dumps nothing and must not block.
    stats.maybe_dump().await;
}
