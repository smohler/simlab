mod api;
mod config;
mod coordinate;
mod coordinator;
mod logging;

use crate::logging::SERVICE;

#[tokio::main]
async fn main() {
    shared::utils::logging::init_logging("SERVER");
    tracing::info!(service = SERVICE, "[{}] Starting task queue", SERVICE);
    coordinate::run().await;
}

#[cfg(test)]
mod tests {
    // No tests: this file is the binary root. It only declares modules and
    // runs `main`, which initialises global tracing and then blocks forever in
    // `coordinate::run()` (binds a socket, serves until shutdown). There is no
    // return value, no branch and no pure helper to assert on. The behaviour
    // it wires up is covered where it lives: `logging.rs` tests pin the
    // "SERVER" service tag main passes to `init_logging`, and the routes are
    // exercised end to end by `server/tests/`.
}
