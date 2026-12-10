mod connect;
mod executor;
mod heartbeat;
mod logging;
mod metrics;
mod pool;
mod probe;
mod registry;
mod simulation;
mod validator;

use connect::{BoxError, RunOptions, connect_and_run};
use metrics::ClientMetrics;
use pool::Device;
use shared::communication::https::HttpsClientCommunication;
use shared::logging as shared_logging;
use std::env;
use tokio::time::{Duration, sleep};

#[tokio::main]
async fn main() {
    // The exec probe: no tracing, no network, an exit code the kubelet reads.
    if env::args().nth(1).as_deref() == Some("--probe") {
        std::process::exit(probe::run());
    }
    shared_logging::init_logging("CLIENT");
    match pool::from_env() {
        Ok(devices) => pool::run_all(devices, |device| run_device(device, read_options())).await,
        Err(e) => {
            log_config_error(&e);
            std::process::exit(2);
        }
    }
}

/// One device's whole life: its own metrics (a fresh `read_options`), its own reconnect loop,
/// and its own metrics file when it ends.
async fn run_device(device: Device, options: RunOptions) {
    log_startup(&device.id, &options);
    let metrics = options.metrics.clone();
    run_client_loop(&device, options).await;
    if let Err(e) = metrics.write_to_file(&device.id) {
        log_metrics_error(&device.id, &e);
    }
}

fn read_options() -> RunOptions {
    RunOptions {
        test_mode: env::var("TEST_MODE").unwrap_or_else(|_| "false".to_string()) == "true",
        max_tasks: env::var("MAX_TASKS").ok().and_then(|s| s.parse().ok()),
        metrics: ClientMetrics::new(),
    }
}

async fn run_client_loop(device: &Device, options: RunOptions) {
    loop {
        match connect(device, options.clone()).await {
            Ok(_) => break,
            Err(e) => {
                log_connection_error(&device.id, &e);
                sleep(Duration::from_secs(2)).await;
            }
        }
    }
}

/// A fresh transport instance per attempt and per device: pooled devices share nothing.
/// HTTP polling is the only transport; the NATS and ThinNats ones were deleted, and with them
/// `TRANSPORT_TYPE` and `NATS_URL`.
async fn connect(device: &Device, options: RunOptions) -> Result<(), BoxError> {
    let url = server_url();
    connect_and_run(device, HttpsClientCommunication::new(), &url, options).await
}

fn server_url() -> String {
    env::var("SERVER_URL").unwrap_or_else(|_| "http://server:8080".to_string())
}

fn log_startup(client_id: &str, options: &RunOptions) {
    if options.test_mode {
        log_test_mode(client_id, options.max_tasks);
    } else {
        log_normal_mode(client_id);
    }
}

fn log_test_mode(client_id: &str, max_tasks: Option<usize>) {
    use crate::logging::{CONNECTING, SERVICE};
    tracing::info!(
        service = SERVICE,
        client_id = %client_id,
        max_tasks = ?max_tasks,
        "{} [{}] Starting in TEST MODE (max_tasks: {:?})",
        CONNECTING, SERVICE, max_tasks
    );
}

fn log_normal_mode(client_id: &str) {
    use crate::logging::{CONNECTING, SERVICE};
    tracing::info!(
        service = SERVICE,
        client_id = %client_id,
        "{} [{}] Starting (transport: HTTPS polling)",
        CONNECTING, SERVICE
    );
}

fn log_connection_error(client_id: &str, e: &dyn std::fmt::Display) {
    use crate::logging::{DISCONNECTED, SERVICE};
    tracing::error!(
        service = SERVICE,
        client_id = %client_id,
        error = %e,
        "{} [{}] Connection error, retrying in 2s: {}",
        DISCONNECTED, SERVICE, e
    );
}

/// A bad pool configuration is fatal (exit 2): a pod that guessed its devices would run
/// someone else's, or none, while looking healthy.
fn log_config_error(e: &str) {
    use crate::logging::{SERVICE, STATE_ERROR};
    tracing::error!(
        service = SERVICE,
        error = %e,
        "{} [{}] Device configuration error: {}",
        STATE_ERROR, SERVICE, e
    );
}

fn log_metrics_error(client_id: &str, e: &dyn std::fmt::Display) {
    use crate::logging::{SERVICE, STATE_ERROR};
    tracing::error!(
        service = SERVICE,
        client_id = %client_id,
        error = %e,
        "{} [{}] Failed to write metrics: {}",
        STATE_ERROR, SERVICE, e
    );
}

#[cfg(test)]
mod tests {
    // Everything past `read_options` needs a live server, so what is covered is the two pure
    // decisions main makes before it connects: which URL it polls, and which options the
    // environment produces. `run_client_loop` retries forever and `connect` only builds the
    // transport, so both belong to the end-to-end suite. The environment is process-global,
    // so every test here holds `ENV_LOCK` for its whole body - without it the default parallel
    // runner would let one test's overrides leak into another's assertions.
    use super::*;

    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Held for a whole test. Poisoning is ignored: a failed test still frees the variables.
    fn env_lock() -> std::sync::MutexGuard<'static, ()> {
        ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Set or clear a variable for the rest of the test.
    fn set_env(key: &str, value: Option<&str>) {
        match value {
            Some(value) => unsafe { env::set_var(key, value) },
            None => unsafe { env::remove_var(key) },
        }
    }

    fn options_from(mode: Option<&str>, tasks: Option<&str>) -> RunOptions {
        set_env("TEST_MODE", mode);
        set_env("MAX_TASKS", tasks);
        read_options()
    }

    #[test]
    fn the_server_url_defaults_to_the_fleet_service_and_can_be_overridden() {
        let _env = env_lock();
        set_env("SERVER_URL", None);
        assert_eq!(server_url(), "http://server:8080");
        set_env("SERVER_URL", Some("http://elsewhere:9090"));
        assert_eq!(server_url(), "http://elsewhere:9090");
    }

    #[test]
    fn the_options_come_from_the_environment() {
        let _env = env_lock();
        let defaults = options_from(None, None);
        assert!(!defaults.test_mode);
        assert_eq!(defaults.max_tasks, None);

        let configured = options_from(Some("true"), Some("3"));
        assert!(configured.test_mode);
        assert_eq!(configured.max_tasks, Some(3));
    }

    #[test]
    fn unparseable_settings_are_dropped_rather_than_rejected() {
        let _env = env_lock();
        // "yes" is not "true" and "many" is not a number, yet the client starts anyway with
        // the defaults - a typo in a manifest is silent.
        let sloppy = options_from(Some("yes"), Some("many"));
        assert!(!sloppy.test_mode);
        assert_eq!(sloppy.max_tasks, None);
    }
}
