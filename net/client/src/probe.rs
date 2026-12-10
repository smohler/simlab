//! `client --probe`: the pod's readiness and liveness check. It resolves the same device list
//! the running process did (`pool::from_env`) and asks whether every device's heartbeat file
//! is fresh. No tracing, no network — it runs every few seconds per pod, and an exec probe
//! that dialled the state service would measure the state service, not this pod.
//!
//! The file is touched only while a device's poll loop is turning or its session is busy with
//! a task or a downtime (`heartbeat::Busy`), and only after it has registered
//! (`heartbeat::beside` starts after `register_until_ok`), so an unregistered or wedged device
//! is never Ready, and a busy one is never restarted. 12 s is the old compose healthcheck's
//! threshold, kept.

use crate::pool::{self, Device};
use std::path::Path;
use std::time::{Duration, SystemTime};

/// A heartbeat older than this is stale. Six report intervals (`REPORT_INTERVAL_MS` = 2 s).
pub(crate) const STALE_AFTER: Duration = Duration::from_secs(12);

/// Exit code: 0 all fresh, 1 any stale or missing (ids on stderr), 2 a config error.
pub(crate) fn run() -> i32 {
    let devices = match pool::from_env() {
        Ok(devices) => devices,
        Err(e) => {
            eprintln!("client --probe: {e}");
            return 2;
        }
    };
    let stale = stale(&devices, mtime, SystemTime::now());
    if stale.is_empty() {
        return 0;
    }
    eprintln!("client --probe: stale heartbeat: {}", stale.join(", "));
    1
}

fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The ids whose heartbeat is missing or older than `STALE_AFTER`, in device order.
pub(crate) fn stale(
    devices: &[Device],
    modified: impl Fn(&Path) -> Option<SystemTime>,
    now: SystemTime,
) -> Vec<String> {
    devices
        .iter()
        .filter(|d| !fresh(modified(&d.heartbeat), now))
        .map(|d| d.id.clone())
        .collect()
}

/// A timestamp in the future (clock skew) reads as age zero rather than stale.
fn fresh(modified: Option<SystemTime>, now: SystemTime) -> bool {
    modified.is_some_and(|at| now.duration_since(at).unwrap_or(Duration::ZERO) < STALE_AFTER)
}
