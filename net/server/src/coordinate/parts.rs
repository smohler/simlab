//! Coordinator component construction, moved out of `server/src/main.rs`.

use super::boot::Boot;
use crate::coordinator::{ClientManager, ServerTaskQueue, TaskHandler};
use std::sync::Arc;

/// The long-lived coordinator components the API shares.
pub struct Parts {
    pub task_handler: Arc<TaskHandler>,
    pub task_queue: Arc<ServerTaskQueue>,
}

pub fn build(boot: &Boot) -> Parts {
    let client_manager = Arc::new(ClientManager::new(boot.state_db.clone()));
    Parts {
        task_handler: Arc::new(TaskHandler::new(client_manager)),
        task_queue: Arc::new(ServerTaskQueue::new()),
    }
}
