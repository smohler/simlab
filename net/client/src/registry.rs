use crate::logging::{CAPABILITIES_LOADED, CONNECTED, SERVICE, STATE_ERROR, VALIDATION_FAILED};
use shared::models::operation::Operation;
use crate::connect::BoxError;
use crate::pool::Device;
use shared::state_db::DeviceCapabilities;
use std::env;
use std::time::Duration;
use tokio::time::sleep;

fn database_url() -> String {
    env::var("DATABASE_URL").unwrap_or_else(|_| "http://database:9090".to_string())
}

fn status_error(context: &str, status: reqwest::StatusCode) -> Box<dyn std::error::Error> {
    format!("{} failed with status: {}", context, status).into()
}

pub(crate) async fn register_client_with_database(
    client_id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let response = post_registration(client_id).await?;

    if response.status().is_success() {
        log_registered(client_id);
        Ok(())
    } else {
        Err(status_error("Registration", response.status()))
    }
}

async fn post_registration(client_id: &str) -> reqwest::Result<reqwest::Response> {
    let payload = serde_json::json!({
        "client_id": client_id,
        "state": "AVAILABLE"
    });

    reqwest::Client::new()
        .post(format!("{}/clients", database_url()))
        .json(&payload)
        .send()
        .await
}

/// What a device advertises: its own operations, or transfer,seal when SINGLE mode left
/// `DEVICE_OPERATIONS` unset. Unknown names are dropped, as they always were.
pub(crate) fn advertised(device: &Device) -> Vec<Operation> {
    let names = device.operations.clone().unwrap_or_else(|| vec!["transfer".into(), "seal".into()]);
    names.iter().filter_map(|s| Operation::parse(s.trim()).ok()).collect()
}

async fn send_capabilities_to_database(
    database_url: &str,
    client_id: &str,
    capabilities: &DeviceCapabilities,
) -> Result<(), Box<dyn std::error::Error>> {
    let client = reqwest::Client::new();
    let response = client
        .put(format!(
            "{}/clients/{}/capabilities",
            database_url, client_id
        ))
        .json(capabilities)
        .send()
        .await?;

    if response.status().is_success() {
        Ok(())
    } else {
        Err(status_error("Capability registration", response.status()))
    }
}

pub(crate) async fn register_device_capabilities(device: &Device) -> Result<(), BoxError> {
    let operations = advertised(device);
    if operations.is_empty() {
        log_no_valid_operations(&device.id);
        return Ok(());
    }

    let capabilities = DeviceCapabilities::new(device.device_type.clone(), operations.clone());
    send_capabilities_to_database(&database_url(), &device.id, &capabilities).await?;
    log_capabilities_registered(&device.id, &device.device_type, &operations);
    Ok(())
}

/// Registration and capabilities as a PAIR, retried until both succeed. A device that went
/// on without them was invisible to the scheduler for the whole run: the spike measured one
/// registering before the state service was up, and nothing re-registered it. The session
/// (and so the heartbeat that makes the pod Ready) starts only after this returns.
pub(crate) async fn register_until_ok(device: &Device) {
    retry_until_ok(|attempt| register_once(device, attempt), sleep).await;
}

async fn register_once(device: &Device, attempt: u32) -> Result<(), BoxError> {
    let result = match register_client_with_database(&device.id).await {
        Ok(()) => register_device_capabilities(device).await,
        Err(e) => Err(e),
    };
    if let Err(e) = &result {
        log_registration_failed(&device.id, attempt, e.as_ref());
    }
    result
}

/// Run `attempt(0)`, `attempt(1)`, ... until one succeeds, sleeping `backoff(n)` after the
/// n-th failure. Returns how many attempts it took. Generic over the sleep so a test can run
/// it on paused time.
pub(crate) async fn retry_until_ok<A, AF, E, S, SF>(mut attempt: A, mut sleep: S) -> u32
where
    A: FnMut(u32) -> AF,
    AF: Future<Output = Result<(), E>>,
    S: FnMut(Duration) -> SF,
    SF: Future<Output = ()>,
{
    let mut n = 0;
    while attempt(n).await.is_err() {
        sleep(backoff(n)).await;
        n += 1;
    }
    n + 1
}

/// 250 ms doubling per failure, capped at 5 s.
pub(crate) fn backoff(attempt: u32) -> Duration {
    let doubled = 250u64.saturating_mul(1u64 << attempt.min(16));
    Duration::from_millis(doubled).min(Duration::from_secs(5))
}

fn log_registration_failed(client_id: &str, attempt: u32, e: &dyn std::error::Error) {
    tracing::error!(
        service = SERVICE,
        client_id = %client_id,
        attempt = attempt + 1,
        error = %e,
        "{} [{}] Registration failed (attempt {}), retrying in {:?}: {}",
        STATE_ERROR, SERVICE, attempt + 1, backoff(attempt), e
    );
}

fn log_registered(client_id: &str) {
    tracing::info!(
        service = SERVICE,
        client_id = %client_id,
        "{} [{}] Registered with database",
        CONNECTED, SERVICE
    );
}

fn log_no_valid_operations(client_id: &str) {
    tracing::info!(
        service = SERVICE,
        client_id = %client_id,
        "{} [{}] No valid operations configured, skipping capability registration",
        VALIDATION_FAILED, SERVICE
    );
}

fn log_capabilities_registered(client_id: &str, device_type: &str, operations: &[Operation]) {
    tracing::info!(
        service = SERVICE,
        client_id = %client_id,
        device_type = %device_type,
        operations = ?operations,
        "{} [{}] Device capabilities registered: {} ({:?})",
        CAPABILITIES_LOADED, SERVICE, device_type, operations
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_error_renders_the_original_registration_message() {
        let error = status_error("Registration", reqwest::StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            error.to_string(),
            "Registration failed with status: 500 Internal Server Error"
        );
    }

    #[test]
    fn status_error_renders_the_original_capability_message() {
        let error = status_error("Capability registration", reqwest::StatusCode::NOT_FOUND);
        assert_eq!(
            error.to_string(),
            "Capability registration failed with status: 404 Not Found"
        );
    }
}
