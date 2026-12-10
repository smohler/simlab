use crate::logging::{CLIENT_REGISTERED, CLIENT_UPDATED, DB_WRITE, SERVICE};
use crate::traits::{DatabaseBackend, DbError};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use shared::state_db::{ClientState, DeviceCapabilities};
use std::sync::Arc;

mod beats;
mod stamps;

#[derive(Serialize, Deserialize)]
pub struct RegisterRequest {
    pub client_id: String,
}

#[derive(Serialize, Deserialize)]
pub struct SetStateRequest {
    pub state: ClientState,
}

impl IntoResponse for DbError {
    fn into_response(self) -> Response {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(self)).into_response()
    }
}

pub fn create_router(backend: Arc<dyn DatabaseBackend>) -> Router {
    Router::new()
        .merge(client_routes())
        .merge(capability_routes())
        .merge(stamps::stamp_routes())
        .merge(beats::beat_routes())
        .with_state(backend)
}

fn client_routes() -> Router<Arc<dyn DatabaseBackend>> {
    Router::new()
        .route("/health", get(health))
        .route("/clients", post(register_client))
        .route("/clients/{client_id}/state", put(set_state))
}

fn capability_routes() -> Router<Arc<dyn DatabaseBackend>> {
    Router::new()
        .route("/clients/{client_id}/capabilities", put(set_capabilities))
}

async fn health(
    State(backend): State<Arc<dyn DatabaseBackend>>,
) -> Result<Json<&'static str>, DbError> {
    backend.health_check().await?;
    Ok(Json("OK"))
}

fn log_registering(client_id: &str) {
    tracing::info!(
        service = SERVICE,
        client_id = %client_id,
        "{} [{}] Registering client",
        CLIENT_REGISTERED, SERVICE
    );
}

fn log_registered(client_id: &str) {
    tracing::info!(
        service = SERVICE,
        client_id = %client_id,
        "{} [{}] Client registered successfully",
        CLIENT_REGISTERED, SERVICE
    );
}

async fn register_client(
    State(backend): State<Arc<dyn DatabaseBackend>>,
    Json(req): Json<RegisterRequest>,
) -> Result<StatusCode, DbError> {
    log_registering(&req.client_id);
    backend.register_client(req.client_id.clone()).await?;
    log_registered(&req.client_id);
    Ok(StatusCode::CREATED)
}

async fn set_state(
    State(backend): State<Arc<dyn DatabaseBackend>>,
    Path(client_id): Path<String>,
    Json(req): Json<SetStateRequest>,
) -> Result<StatusCode, DbError> {
    tracing::debug!(
        service = SERVICE,
        client_id = %client_id,
        state = ?req.state,
        "{} [{}] Client state updated: {:?}",
        CLIENT_UPDATED, SERVICE, req.state
    );

    backend.set_state(&client_id, req.state).await?;
    Ok(StatusCode::OK)
}

async fn set_capabilities(
    State(backend): State<Arc<dyn DatabaseBackend>>,
    Path(client_id): Path<String>,
    Json(capabilities): Json<DeviceCapabilities>,
) -> Result<StatusCode, DbError> {
    tracing::info!(
        service = SERVICE,
        client_id = %client_id,
        device_type = %capabilities.device_type,
        operations = ?capabilities.operations,
        "{} [{}] Setting capabilities for client: {} ({:?})",
        DB_WRITE, SERVICE, capabilities.device_type, capabilities.operations
    );

    backend.set_capabilities(&client_id, capabilities).await?;
    Ok(StatusCode::OK)
}

#[cfg(test)]
mod tests;
