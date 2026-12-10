mod api;
mod backends;
mod config;
mod logging;
mod traits;

use crate::logging::{SERVICE, traced};
use backends::{PostgresBackend, postgres::redacted};
use config::DatabaseConfig;
use shared::logging as shared_logging;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    shared_logging::init_logging("DATABASE");

    let config = DatabaseConfig::from_env();
    let backend = determine_backend(&config).await;
    let app = traced(api::create_router(backend));

    tracing::info!(
        service = SERVICE,
        addr = %config.socket_addr,
        "[{}] Database service starting on {}", SERVICE, config.socket_addr
    );

    let listener = tokio::net::TcpListener::bind(config.socket_addr)
        .await
        .expect("Failed to bind");

    axum::serve(listener, app).await.expect("Server error");
}

async fn determine_backend(config: &DatabaseConfig) -> Arc<dyn traits::DatabaseBackend> {
    match config.backend_type.as_str() {
        "postgres" => postgres_backend(config).await,
        other => refuse(other),
    }
}

/// Postgres is the one backend the service runs: the fleet asks for it by name
/// (`BACKEND=postgres`) and it is the only store that persists stamps and heartbeats.
/// `sqlite`, `in_memory` and `surreal` were others, all deleted; the in-memory one survives
/// only as the route tests' fake.
const SUPPORTED: &str = "postgres";

/// A name this build cannot serve is a deployment error, not a reason to serve a volatile
/// store under a durable name. Falling through to in-memory here is how ten compose files
/// spent their whole life asking for one backend and getting another.
fn refuse(name: &str) -> ! {
    panic!(
        "DB_BACKEND/BACKEND={:?} is not a backend this build supports; expected {}",
        name, SUPPORTED
    );
}

/// The startup line S-100 asks for, emitted once the backend is actually serving rather
/// than when it was requested.
fn announce(backend: &str, detail: &str) {
    tracing::info!(
        service = SERVICE,
        backend,
        detail,
        "[{}] Using {} backend: {}", SERVICE, backend, detail
    );
}

async fn postgres_backend(config: &DatabaseConfig) -> Arc<dyn traits::DatabaseBackend> {
    let url = redacted(&config.postgres.url);
    match PostgresBackend::new(&config.postgres).await {
        Ok(backend) => {
            announce("postgres", &url);
            Arc::new(backend)
        }
        Err(e) => panic!("postgres backend at {url} could not be reached: {e}"),
    }
}

#[cfg(test)]
mod tests {
    // `determine_backend` is the only branch in the binary, and since S-100 it fails rather
    // than degrades: a backend name other than postgres aborts startup. The old behaviour was
    // to fall through to in-memory in silence, which is invisible at the API - a caller cannot
    // tell a durable store from a volatile one - so the refusal is pinned here in place of the
    // fallback. `main` binds a socket and serves forever, so it is not covered; its router is
    // covered in api.rs.
    use super::*;

    fn named_config(backend_type: &str) -> DatabaseConfig {
        DatabaseConfig {
            backend_type: backend_type.to_string(),
            ..DatabaseConfig::default()
        }
    }

    #[tokio::test]
    #[should_panic(expected = "is not a backend this build supports")]
    async fn an_unknown_backend_name_is_refused_by_name() {
        determine_backend(&named_config("redis")).await;
    }

    /// The deleted backends are refused like any other name, never served as postgres.
    #[tokio::test]
    #[should_panic(expected = "\"in_memory\" is not a backend this build supports")]
    async fn a_deleted_backend_name_is_refused_by_name() {
        determine_backend(&named_config(&config::normalize_name("in-memory"))).await;
    }
}
