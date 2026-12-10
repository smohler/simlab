// Moved out of `shared/src/communication/task_queue/in_memory.rs` (T-163): the two
// bookkeeping clusters that `InMemoryTaskQueue` used to own outright.
//
// `QueueStats` takes the `metrics` + `last_stats_dump` fields and the five methods
// that only ever touched them (`increment_submitted`, `log_empty_poll`,
// `update_completion_metrics`, `maybe_dump_stats`, and the inline
// `total_polls += 1`). `TaskTimings` takes `task_metadata`, the private
// `TaskMetadata` record, and the three methods that only ever touched it
// (`track_task_metadata`, `calculate_queue_time`, `check_stuck_tasks`). Neither
// group ever read a field of the other, which is what made the queue read as
// three types wearing one name.
//
// Behavior-preserving: every counter is bumped in the same place and order, the
// 30s dump window and 60s stuck-task window keep their values, the same
// `inmemorylog` call sites fire with the same arguments, and `queue_time` still
// removes the entry it reads (so a second report for one task still yields 0).

use super::inmemorylog::{self, QueueMetrics};
use super::TaskAssignment;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, RwLock};

/// How often the aggregate statistics line is emitted
const STATS_DUMP_INTERVAL: Duration = Duration::from_secs(30);

/// How long a task may sit in the queue before it is reported as stuck
const STUCK_TASK_AGE: Duration = Duration::from_secs(60);

/// Queue counters plus the clock that rate-limits the statistics dump.
#[derive(Clone)]
pub(super) struct QueueStats {
    metrics: Arc<RwLock<QueueMetrics>>,
    last_dump: Arc<Mutex<Instant>>,
}

impl Default for QueueStats {
    fn default() -> Self {
        Self {
            metrics: Arc::new(RwLock::new(QueueMetrics::default())),
            last_dump: Arc::new(Mutex::new(Instant::now())),
        }
    }
}

impl QueueStats {
    /// Emit the statistics line if the dump interval has elapsed
    pub(super) async fn maybe_dump(&self) {
        let mut last_dump = self.last_dump.lock().await;
        let now = Instant::now();
        if now.duration_since(*last_dump) > STATS_DUMP_INTERVAL {
            let metrics = self.metrics.read().await;
            inmemorylog::stats(&metrics);
            drop(metrics);
            *last_dump = now;
        }
    }

    /// Count a submitted task
    pub(super) async fn count_submitted(&self) {
        self.metrics.write().await.total_submitted += 1;
    }

    /// Count a poll, whether or not it yields a task
    pub(super) async fn count_poll(&self) {
        self.metrics.write().await.total_polls += 1;
    }

    /// Count a poll that found nothing, and log it
    pub(super) async fn count_empty_poll(&self, device_id: &str) {
        self.metrics.write().await.empty_polls += 1;
        inmemorylog::empty_poll(device_id);
    }

    /// Count a completion; true every hundredth one, which triggers a dump
    pub(super) async fn count_completed(&self) -> bool {
        let mut metrics = self.metrics.write().await;
        metrics.total_completed += 1;
        metrics.total_completed % 100 == 0
    }
}

/// When each in-flight task was submitted, for time-in-queue reporting.
#[derive(Clone, Default)]
pub(super) struct TaskTimings {
    entries: Arc<RwLock<HashMap<String, Entry>>>,
}

/// One task's submission record
#[derive(Debug, Clone)]
struct Entry {
    workflow_id: String,
    submitted_at: Instant,
}

impl TaskTimings {
    /// Record the submission time of a task
    pub(super) async fn track(&self, assignment: &TaskAssignment) {
        let entry = Entry {
            workflow_id: assignment.workflow_id.clone(),
            submitted_at: Instant::now(),
        };
        self.entries
            .write()
            .await
            .insert(assignment.task_id.clone(), entry);
    }

    /// Take a task's time in queue, in milliseconds; 0 if it was never tracked
    pub(super) async fn queue_time(&self, task_id: &str) -> u128 {
        let mut entries = self.entries.write().await;
        match entries.remove(task_id) {
            Some(entry) => entry.submitted_at.elapsed().as_millis(),
            None => 0,
        }
    }

    /// Warn about every tracked task older than the stuck-task window
    pub(super) async fn warn_on_stuck(&self) {
        let entries = self.entries.read().await;
        let now = Instant::now();
        for (task_id, entry) in entries.iter() {
            let age = now.duration_since(entry.submitted_at);
            if age > STUCK_TASK_AGE {
                inmemorylog::stuck_task(task_id, &entry.workflow_id, age.as_secs());
            }
        }
    }
}
