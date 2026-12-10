//! S-155: the liveness route, kept out of `api.rs` (262 LOC, already over the 250 limit)
//! for the same reason as `stamps.rs`.
//!
//! `PUT /clients/{id}/heartbeat` takes a `Report` — what the device knows — and this service
//! stamps the time. That split is the point: docker's own `healthcheck:` verdict lives in the
//! daemon where no reader in the fleet can reach it, so liveness has to land in the state
//! service to be worth anything. `GET /clients/heartbeats`, the read, had no caller in the
//! fleet and was deleted; the tests read back through the backend.

use crate::logging::{DB_WRITE, SERVICE};
use crate::traits::{DatabaseBackend, DbError};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::put,
};
use shared::liveness::{DEFAULT_SILENT_AFTER_MS, DeviceBeat, Heartbeat, Report, now_ms};
use std::sync::Arc;

pub fn beat_routes() -> Router<Arc<dyn DatabaseBackend>> {
    Router::new()
        .route("/clients/{client_id}/heartbeat", put(put_heartbeat))
}

/// The time is taken HERE, from this service's clock. A device that could name its own
/// `reported_ms` could report itself alive forever with a skewed or frozen clock, which is
/// the same class of defect as a healthcheck that only proves the process is up.
async fn put_heartbeat(
    State(backend): State<Arc<dyn DatabaseBackend>>,
    Path(client_id): Path<String>,
    Json(report): Json<Report>,
) -> Result<StatusCode, DbError> {
    let beat = Heartbeat { reported_ms: now_ms(), poll: report.poll };
    tracing::trace!(
        service = SERVICE,
        client_id = %client_id,
        verdict = beat.verdict(beat.reported_ms, DEFAULT_SILENT_AFTER_MS).as_str(),
        "{} [{}] Heartbeat from {}",
        DB_WRITE, SERVICE, client_id
    );

    backend.put_heartbeat(DeviceBeat { client_id, beat }).await?;
    Ok(StatusCode::OK)
}

#[cfg(test)]
#[path = "beats_test.rs"]
mod beats_test;
