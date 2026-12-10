//! S-102a: the two stamp routes, kept out of `api.rs` (259 LOC, already over the 250 limit).
//! `POST /stamps` is an upsert, so the fleet calls it once per lifecycle transition with
//! whatever it knows; `GET /workflows/{id}/stamps` is what reconstructs one experiment's
//! metrics. A refusing backend returns 500 with the `BACKEND=postgres` message — loud on
//! purpose, since a 200 that stored nothing is the failure this table exists to remove.

use crate::logging::{DB_QUERY, DB_WRITE, SERVICE};
use crate::traits::{DatabaseBackend, DbError, Stamp};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use std::sync::Arc;

pub fn stamp_routes() -> Router<Arc<dyn DatabaseBackend>> {
    Router::new()
        .route("/stamps", post(put_stamp))
        .route("/workflows/{workflow_id}/stamps", get(get_stamps))
        .route("/workflows", get(get_workflows))
}

/// INFO, not DEBUG (S-154): the fleet runs `RUST_LOG=info`, so at DEBUG a run carrying 63
/// successful writes left this container's log at 0 lines. Postgres cannot stand in for it
/// (`log_statement=none`), so this is the only place a stamp write is observable — which is
/// also why it now logs AFTER the write: at INFO the line gets read as evidence of one.
async fn put_stamp(
    State(backend): State<Arc<dyn DatabaseBackend>>,
    Json(stamp): Json<Stamp>,
) -> Result<StatusCode, DbError> {
    let written = stamp.clone();
    backend.put_stamp(stamp).await?;

    tracing::info!(
        service = SERVICE,
        task_id = %written.task_id,
        workflow_id = %written.workflow_id,
        status = %written.status,
        "{} [{}] Stamp recorded: {} is {}",
        DB_WRITE, SERVICE, written.task_id, written.status
    );
    Ok(StatusCode::OK)
}

/// INFO for the same reason as the write above: reading a workflow's stamps back is hop 4,
/// and this is the only service that can report it happened.
async fn get_stamps(
    State(backend): State<Arc<dyn DatabaseBackend>>,
    Path(workflow_id): Path<String>,
) -> Result<Json<Vec<Stamp>>, DbError> {
    let stamps = backend.get_stamps(&workflow_id).await?;

    tracing::info!(
        service = SERVICE,
        workflow_id = %workflow_id,
        task_count = stamps.len(),
        "{} [{}] Get stamps for {}: {} tasks",
        DB_QUERY, SERVICE, workflow_id, stamps.len()
    );

    Ok(Json(stamps))
}

/// Every workflow holding a stamp. The fleet's teardown archives each, since the database
/// dies with the fleet and any number of runs may have used it.
async fn get_workflows(
    State(backend): State<Arc<dyn DatabaseBackend>>,
) -> Result<Json<Vec<String>>, DbError> {
    let workflows = backend.workflows().await?;
    tracing::info!(service = SERVICE, count = workflows.len(), "{} [{}] List workflows: {}",
        DB_QUERY, SERVICE, workflows.len());
    Ok(Json(workflows))
}

#[cfg(test)]
#[path = "stampstests.rs"]
mod stampstests;
