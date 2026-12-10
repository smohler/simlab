//! Startup/config-load phase, moved out of `server/src/main.rs` (the head of
//! `run_task_coordinator`): config, then the state database, with both
//! database-selection log messages.

use crate::config::ServerConfig;
use crate::logging::SERVICE;
use shared::db_client::DatabaseClient;
use shared::state_db::{InMemoryStateDatabase, StateDatabase};
use std::sync::Arc;

/// Everything produced before any coordinator component is constructed.
pub struct Boot {
    pub config: ServerConfig,
    pub state_db: Arc<dyn StateDatabase>,
}

pub fn load() -> Boot {
    let config = ServerConfig::from_env();
    let state_db = state_db(&config);
    Boot { config, state_db }
}

/// Remote database service when `DATABASE_URL` is set (the fleet always sets it), else
/// in-memory, which persists no stamps.
fn state_db(config: &ServerConfig) -> Arc<dyn StateDatabase> {
    match config.database_url.clone() {
        Some(db_url) => remote(db_url),
        None => local(),
    }
}

fn remote(db_url: String) -> Arc<dyn StateDatabase> {
    tracing::info!(
        service = SERVICE,
        url = %db_url,
        "[{}] Using remote database service: {}", SERVICE, db_url
    );
    Arc::new(DatabaseClient::new(db_url))
}

fn local() -> Arc<dyn StateDatabase> {
    tracing::info!(
        service = SERVICE,
        "[{}] Using local in-memory database",
        SERVICE
    );
    Arc::new(InMemoryStateDatabase::new())
}
