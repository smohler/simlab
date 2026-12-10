//! Handing a queued task to the device that polled for it.
//!
//! Moved from `task_handler.rs` (S-81). The push path that used to live here beside it
//! (`handle_task`: backpressure, assignment, send over a server transport) was deleted
//! with `POST /tasks`, its only entry.

use super::task_handler::TaskHandler;
use crate::logging::SERVICE;

impl TaskHandler {
    /// The QUEUE path's hand-off (S-156): the device that just took work off the queue.
    ///
    /// Recorded by the server as well as by the device because the device may not survive to
    /// report: a container that takes an instruction and dies on receipt leaves the row at
    /// AVAILABLE, which is not merely stale, it is wrong — it offers a dead device more work.
    /// A failure here is logged and dropped; the device already holds the instruction, so
    /// failing the poll would abandon a task that is under way.
    pub async fn hand_off(&self, device_id: &str, task_id: &str) {
        if let Err(e) = self.client_manager.assign_task(device_id, task_id).await {
            tracing::warn!(
                service = SERVICE,
                client_id = %device_id,
                task_id = %task_id,
                error = %e,
                "[{}] Device state not recorded at hand-off: {}", SERVICE, e
            );
        }
    }
}
