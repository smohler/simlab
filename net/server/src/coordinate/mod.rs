//! Queue startup: config and state database, the coordinator components, then the one
//! HTTP listener. Moved out of `server/src/main.rs` (the old `run_task_coordinator`).
//!
//! The transport selection (NATS / ThinNats / HTTPS), the client-message receiver loop and
//! the orchestrator callback client were deleted: the fleet runs HTTP polling only, and
//! nothing fed the receiver once the routes that did were gone.

mod boot;
mod parts;
mod serve;

use crate::logging::SERVICE;
use tokio::time::{Duration, sleep};

pub async fn run() {
    let boot = boot::load();
    let parts = parts::build(&boot);
    serve::start(&boot, &parts).await;
    tracing::info!(service = SERVICE, "[{}] Task queue ready, waiting for tasks", SERVICE);
    keep_alive().await;
}

/// No shutdown path: the process runs until killed.
async fn keep_alive() {
    loop {
        sleep(Duration::from_secs(1)).await;
    }
}
