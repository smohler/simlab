//! Moved out of `task_runner.rs` (S-38), which crossed the file-length limit when the
//! device stopped inventing its own timing. Behavior-preserving: the same two functions,
//! the same env variable, called from the same place.
//!
//! The host owns durations. This is only the conversion from the simulated minutes it
//! assigned into the real sleep the container performs.

use std::env;
use std::time::Duration;

/// Real milliseconds per simulated minute, written into the container by the fleet manifest
/// (`net/bridge/src/cluster/manifest.rs`). The ONE conversion in the system — the host applies
/// the same factor in `transport::Real`, so a device scaling differently would execute a
/// different experiment from the one being measured.
const TIME_FACTOR_ENV: &str = "TIME_FACTOR";
const DEFAULT_TIME_FACTOR: f64 = 1.0;

/// Simulated minutes a failed device stays out of service, written into the container by
/// the fleet manifest (S-57). Simulated, not real: the factor above is this device's.
const DOWNTIME_ENV: &str = "DOWNTIME";

/// Simulated minutes the host told this device to spend.
///
/// The assignment text arrives in the message's `task_type` slot: `assignment_to_task`
/// (`net/server/src/api/routes/submit.rs`) keeps the posted `payload` and drops the
/// posted `task_type`, and `TaskHandler::task_to_message` forwards that payload in the
/// `task_type` field. Parsing the string rather than a named field is deliberate — a
/// device that cannot find a duration executes nothing, which is loud in the host's
/// own timing rather than silently plausible.
fn assigned_minutes(assignment: &str) -> Option<f64> {
    let parsed: serde_json::Value = serde_json::from_str(assignment).ok()?;
    parsed.get("duration_min")?.as_f64()
}

/// Assigned simulated minutes -> real sleep. `None` when there is nothing to execute:
/// no duration, a non-positive one, or a factor that scales it away.
///
/// `factor` is a parameter, not an env read, so a test can pin the arithmetic without
/// touching a process-global the async tests would race on.
pub(super) fn real_delay(assignment: &str, factor: f64) -> Option<Duration> {
    real_sleep(assigned_minutes(assignment)?, factor)
}

/// Simulated minutes the host booked a failed device out for (S-57/S-58), scaled by the
/// same one conversion. `None` when the fleet was brought up without a `DOWNTIME`, which is
/// what every fleet before S-57 had — a failed device straight back into service.
pub(super) fn downtime_window(factor: f64) -> Option<Duration> {
    real_sleep(env::var(DOWNTIME_ENV).ok()?.parse::<f64>().ok()?, factor)
}

/// The one place simulated minutes become a real sleep. `None` for anything that is not a
/// positive, finite span: nothing to wait for is not a wait of unknown length.
fn real_sleep(minutes: f64, factor: f64) -> Option<Duration> {
    let ms = minutes * factor;
    (ms.is_finite() && ms > 0.0).then(|| Duration::from_secs_f64(ms / 1000.0))
}

/// The container's scale, or 1.0 when it was brought up without one.
pub(super) fn time_factor() -> f64 {
    env::var(TIME_FACTOR_ENV)
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(DEFAULT_TIME_FACTOR)
}
