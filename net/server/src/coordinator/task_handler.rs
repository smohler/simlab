//! `TaskHandler`: the type, its state, and its constructor.
//!
//! Was 345 lines with one type and 25 methods (S-81). The methods moved out by
//! responsibility into sibling modules, each an additional inherent `impl
//! TaskHandler` block -- Rust allows those to be spread across modules of one crate,
//! so no trait was invented and no call site changed:
//!
//! - `dispatch` -- the queue path's hand-off to the device that polled.
//! - `status`   -- the task-status table this type owns.
//!
//! The push path (`handle_task`, the transport it sent through and the ThinNats
//! backpressure check) and `deadletter` (retry with backoff, then a dead-letter queue)
//! were deleted: `POST /tasks` was their only entry, and no part of the fleet posted
//! to it. A failed task is reported to the host, which owns retries.

use super::client_manager::ClientManager;
use shared::models::workflow::status::TaskResult as TaskStatusResult;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Fields are `pub(super)` rather than private: the `impl` blocks that read them
/// live in sibling modules of `coordinator`. Nothing outside this directory can reach
/// them; `pub(crate)` would genuinely widen it.
pub struct TaskHandler {
    pub(super) client_manager: Arc<ClientManager>,
    pub(super) task_statuses: Arc<RwLock<HashMap<String, TaskStatusResult>>>,
}

impl TaskHandler {
    pub fn new(client_manager: Arc<ClientManager>) -> Self {
        Self {
            client_manager,
            task_statuses: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}
