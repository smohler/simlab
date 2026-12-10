//! Failure injection, moved out of `task_runner.rs` (S-58) when that file crossed the
//! file-length limit — the same move `duration.rs` came from (S-38). Behaviour-preserving:
//! the same rates read from the same `FAIL_RATE`, the same three kinds rolled in the same
//! order, the same seeded stream S-56 gave them.
//!
//! What lives here is the DRAW. The response to a failure is the host's (`maybe_reroute`),
//! and the window a failed device stays out of service is `duration::downtime_window`.

use crate::logging::SERVICE;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::env;
use std::sync::Mutex;

/// Simulated task failure messages drawn on an injected task_failure
const FAILURES: [&str; 5] = [
    "pipette jam",
    "sensor error",
    "plate not found",
    "insufficient volume",
    "calibration error",
];

/// Configuration for task failure simulation
#[derive(Debug, Clone)]
pub struct FailureConfig {
    /// Probability of task execution failure (0.0 - 1.0)
    pub failure_rate: f32,
    /// Probability of device disconnect (0.0 - 1.0)
    pub disconnect_rate: f32,
    /// Probability of device timeout (0.0 - 1.0)
    pub timeout_rate: f32,
}

impl Default for FailureConfig {
    fn default() -> Self {
        Self {
            failure_rate: 0.0,
            disconnect_rate: 0.0,
            timeout_rate: 0.0,
        }
    }
}

/// The rates plus the stream they are rolled against. One per device, built once at
/// startup: `FAIL_RATE` and the seed are spin-up parameters, not per-task ones.
pub struct Injector {
    config: FailureConfig,
    /// Seeded from this device's own seed, hashed from (run seed, device id) by the bridge
    /// (S-56) and handed over as `SEED` or as `devices.json`'s `seed` (`pool::Device`). It was `thread_rng()` per roll, so a `cloud` run's failures could not
    /// be reproduced even with every parameter fixed. Unset means entropy, which is what an
    /// unseeded fleet always had. `Mutex` because `execute_task` takes `&self`.
    rng: Mutex<StdRng>,
}

impl Injector {
    /// `FAIL_RATE` is fleet-wide and still read from the env; the seed is per device, so it
    /// is an argument — one pooled process runs several devices with different seeds.
    pub fn seeded(seed: Option<u64>) -> Self {
        Self::new(load_config(), rng_for(seed))
    }

    pub(super) fn new(config: FailureConfig, rng: StdRng) -> Self {
        Self { config, rng: Mutex::new(rng) }
    }

    /// The rates this device was brought up with, for logging and for the tests that pin
    /// them as probabilities.
    pub fn rates(&self) -> &FailureConfig {
        &self.config
    }

    /// One roll: the injected failure's message, or `None` for a clean execution.
    pub fn check(&self) -> Option<String> {
        let config = &self.config;
        let mut rng = self.rng.lock().unwrap_or_else(|e| e.into_inner());
        let roll: f32 = rng.r#gen();
        let disconnect_max = config.timeout_rate + config.disconnect_rate;
        if roll < config.timeout_rate {
            injected("timeout", "operation timeout")
        } else if roll < disconnect_max {
            injected("disconnect", "device disconnected")
        } else if roll < disconnect_max + config.failure_rate {
            injected("task_failure", FAILURES[rng.gen_range(0..FAILURES.len())])
        } else {
            None
        }
    }
}

/// Logs an injected failure and returns it as the task error message.
fn injected(kind: &str, msg: &str) -> Option<String> {
    tracing::warn!(
        service = SERVICE,
        error = msg,
        "INJECTING FAILURE: {} - {}",
        kind,
        msg
    );
    Some(msg.to_string())
}

/// The headline failure probability, a spin-up parameter written into the container by the
/// fleet manifest (S-55). It is the TOTAL across all three kinds.
const FAIL_RATE_ENV: &str = "FAIL_RATE";

/// Relative shares of the three injected kinds — task_failure : disconnect : timeout — in the
/// orchestrator's own default proportions. They are LABELS on one failure: the host reroutes
/// identically whichever kind is reported, so these decide only which message comes back.
///
/// Integers, normalized in `split`, because they were three hand-rounded multipliers
/// (`total * 0.588` / `0.294` / `0.118`) that summed to 1.0 only by luck of the rounding — a
/// fourth kind, or one digit dropped, and `FAIL_RATE` would silently stop meaning the total.
const KIND_WEIGHTS: [f32; 3] = [10.0, 5.0, 2.0];

fn load_config() -> FailureConfig {
    split(read_rate())
}

/// `FAIL_RATE`, clamped. Unset, unparseable and negative all mean a device that never fails:
/// a fleet brought up without a rate must not invent one.
fn read_rate() -> f32 {
    env::var(FAIL_RATE_ENV)
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0)
        .clamp(0.0, 1.0) as f32
}

/// The headline rate split across the kinds, summing back to it by construction.
///
/// `total` is a parameter, not an env read, so the fraction can be pinned without a
/// process-global the other tests would race on — the same reason `duration::real_delay`
/// takes its factor.
pub(super) fn split(total: f32) -> FailureConfig {
    let [task, disconnect, timeout] = KIND_WEIGHTS;
    let sum = task + disconnect + timeout;
    FailureConfig {
        failure_rate: total * task / sum,
        disconnect_rate: total * disconnect / sum,
        timeout_rate: total * timeout / sum,
    }
}

/// The seed is this device's alone: the bridge hashes it from the run seed and the device id,
/// so all clients of one run reproduce without failing in lockstep. `None` means entropy.
fn rng_for(seed: Option<u64>) -> StdRng {
    match seed {
        Some(seed) => StdRng::seed_from_u64(seed),
        None => StdRng::from_entropy(),
    }
}
