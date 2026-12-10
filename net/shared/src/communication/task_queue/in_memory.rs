// The metrics/stats cluster and the task-timing cluster moved out to
// `inmemorytrack.rs` (T-163); see that file's header for the field-by-field list.
// What is left here owns exactly one thing: the per-device queues and the status
// channel. Behavior-preserving — the trait methods call the extracted helpers in
// the same order the old private methods ran in.

use super::inmemorytrack::{QueueStats, TaskTimings};
use super::{Result, TaskAssignment, TaskQueue, TaskQueueError, TaskStatus, inmemorylog};
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, RwLock, mpsc};

/// Type alias for device task queue to reduce complexity
type DeviceQueue = Arc<Mutex<Vec<TaskAssignment>>>;
type DeviceQueues = Arc<RwLock<HashMap<String, DeviceQueue>>>;

/// In-memory task queue implementation using tokio channels
///
/// Used for local/fast testing mode. Simulates distributed polling/callbacks
/// without network overhead.
pub struct InMemoryTaskQueue {
    /// Per-device task queues
    device_queues: DeviceQueues,
    /// Bounded channel for status updates (capacity 1000). Written ONLY once someone has
    /// subscribed — see `publish`.
    status_tx: Arc<mpsc::Sender<TaskStatus>>,
    /// The original receiver, parked until `status_receiver` takes it. `Some` here means
    /// NOBODY is subscribed, which is what `publish` tests (S-145).
    status_rx: Arc<Mutex<Option<mpsc::Receiver<TaskStatus>>>>,
    /// Task submission timestamps for time-in-queue tracking
    timings: TaskTimings,
    /// Queue counters and the statistics dump clock
    stats: QueueStats,
}

impl InMemoryTaskQueue {
    pub fn new() -> Self {
        let (status_tx, status_rx) = mpsc::channel(1000);
        Self {
            device_queues: Arc::new(RwLock::new(HashMap::new())),
            status_tx: Arc::new(status_tx),
            status_rx: Arc::new(Mutex::new(Some(status_rx))),
            timings: TaskTimings::default(),
            stats: QueueStats::default(),
        }
    }

    /// Hand a status to whoever subscribed through `status_receiver`, and do NOTHING if
    /// nobody has. A task's completion must not fail because of a channel no one reads
    /// (S-145): the `SKIP_ORCHESTRATOR=1` fleets are unsubscribed for their whole life, so
    /// the 1000-slot buffer filled and every later `/complete` 500'd `QueueFull` after a
    /// five-second stall, leaving the caller to conclude the task never finished.
    ///
    /// Nothing is lost by dropping: `WorkflowExecutor::start_execution` subscribes BEFORE it
    /// submits, so no status precedes a subscriber that wants it. A subscribed-but-stuck
    /// reader keeps the old timeout — that one is a real fault and should still be reported.
    async fn publish(&self, status: TaskStatus) -> Result<()> {
        let unsubscribed = self.status_rx.lock().await.is_some();
        if unsubscribed {
            return Ok(());
        }
        tokio::time::timeout(Duration::from_secs(5), self.status_tx.send(status))
            .await
            .map_err(|_| TaskQueueError::QueueFull)?
            .map_err(|_| TaskQueueError::Disconnected)?;
        Ok(())
    }

    /// Get or create a queue for a device
    async fn get_or_create_queue(&self, device_id: &str) -> DeviceQueue {
        let mut queues = self.device_queues.write().await;
        queues
            .entry(device_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(Vec::new())))
            .clone()
    }
}

impl Default for InMemoryTaskQueue {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl TaskQueue for InMemoryTaskQueue {
    async fn submit_task(&self, assignment: TaskAssignment) -> Result<()> {
        let queue = self.get_or_create_queue(&assignment.device_id).await;
        let mut tasks = queue.lock().await;
        tasks.push(assignment.clone());
        let depth = tasks.len();
        drop(tasks);

        self.timings.track(&assignment).await;
        self.stats.count_submitted().await;
        inmemorylog::submitted(&assignment, depth);

        inmemorylog::queue_health(&assignment.device_id, depth);
        self.stats.maybe_dump().await;
        Ok(())
    }

    async fn poll_task(&self, device_id: &str) -> Result<Option<TaskAssignment>> {
        let queue = self.get_or_create_queue(device_id).await;
        let mut tasks = queue.lock().await;
        self.stats.count_poll().await;

        let result = if tasks.is_empty() {
            drop(tasks);
            self.stats.count_empty_poll(device_id).await;
            None
        } else {
            let task = tasks.remove(0);
            inmemorylog::task_polled(device_id, &task, tasks.len());
            drop(tasks);
            Some(task)
        };

        self.timings.warn_on_stuck().await;
        Ok(result)
    }

    async fn report_status(&self, status: TaskStatus) -> Result<()> {
        let task_id = status.task_id().to_string();
        let device_id = status.device_id().to_string();

        let time_in_queue_ms = self.timings.queue_time(&task_id).await;
        let should_dump = self.stats.count_completed().await;
        inmemorylog::status(&task_id, &device_id, &status, time_in_queue_ms);

        if should_dump {
            self.stats.maybe_dump().await;
        }

        self.publish(status).await
    }

    async fn status_receiver(&self) -> Result<mpsc::Receiver<TaskStatus>> {
        // Create a new channel for this receiver
        let (tx, rx) = mpsc::channel(100);

        // Take the original receiver (only works once per queue instance)
        let mut rx_opt = self.status_rx.lock().await;
        if let Some(mut original_rx) = rx_opt.take() {
            // Spawn task to forward messages from bounded to bounded channel
            tokio::spawn(async move {
                while let Some(status) = original_rx.recv().await {
                    if tx.send(status).await.is_err() {
                        break;
                    }
                }
            });
            Ok(rx)
        } else {
            Err(TaskQueueError::Other(
                "Status receiver already taken".to_string(),
            ))
        }
    }
}

impl InMemoryTaskQueue {
    /// Get total number of tasks across all device queues
    pub async fn total_depth(&self) -> usize {
        let queues = self.device_queues.read().await;
        let mut total = 0;
        for queue in queues.values() {
            let tasks = queue.lock().await;
            total += tasks.len();
        }
        total
    }

    /// Get queue depth for a specific device
    pub async fn get_queue_depth(&self, device_id: &str) -> usize {
        let queues = self.device_queues.read().await;
        if let Some(queue) = queues.get(device_id) {
            let tasks = queue.lock().await;
            tasks.len()
        } else {
            0
        }
    }
}
