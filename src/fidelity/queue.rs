//! The `cloud` arm's run: the SAME engine, over the `Cloud` transport, on the
//! `Real` clock (S-41c).
//!
//! One engine, two transports — so there is no second event loop here and nothing
//! re-simulates anything. `local` builds a `Virtual` clock and a `Local`; this
//! builds a `Real` clock and a `Cloud`, and `engine::run_with_devices` is the same
//! function in both cases.
//!
//! **A wire error ends the run.** `Devices::dispatch` cannot fail, so `Cloud`
//! latches the first error and `settle` returns it INSTEAD of the `Results` — a
//! partial run over a broken fleet is not a smaller measurement, it is a wrong one.
//!
//! The queue's address comes from the environment while the bridge cannot bring a
//! fleet up (S-49..S-51 own that); the fallback with `SIMLAB_QUEUE` unset is the
//! pre-S-41c subprocess path, which says so.

use chrono::Utc;

use crate::demand::DemandEvent;
use crate::graph::Graph;
use crate::parameters::Parameters;
use crate::protocol::FacilitySpec;
use crate::scheduler::Switching;
use crate::transport::{Cloud, Real};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use super::{Ranked, Results, Run};

// `QUEUE_ENV` — where the fleet's task queue listens, the port
// the `simlab-queue` relay publishes on the Mac — moved to
// `protocol.rs` at S-122 and is re-exported by `fidelity`, so `fidelity::QUEUE_ENV` still
// resolves for every existing caller. It had to leave: this module is `cfg(feature =
// "cloud")`, and the warning that a facility's `fail_rate` cannot reach an already-deployed
// fleet's devices prints from a DEFAULT build, which has no `queue`. Nothing here reads it —
// `fidelity::cloud` is what checks the environment and picks this arm.

pub(super) fn run(
    params: &Parameters,
    events: &[DemandEvent],
    spec: &FacilitySpec,
    server: String,
) -> Result<Run, String> {
    let graph = Graph::build(params);
    // Before ANY operation is submitted (S-167): a fleet built for another facility holds a
    // device under every id this run addresses, and refuses most of what reaches them.
    if super::census::describes(&server) {
        super::census::agrees(&graph, spec)?;
    }
    let scheduler = switchable(spec)?;
    // The budget is the clock's (S-114): it bounds REAL seconds, and the clock is the only
    // thing that measures those. Cloud only, because `local` runs on a `Virtual` clock —
    // which is the same reason `--time-factor` is inert there.
    let mut clock = Real::new(spec.time_factor).within(spec.time_budget_secs);
    // The clock's origin and the transport's epoch are the same instant, within
    // the two lines between them: both convert with the one `time_factor`.
    let mut devices = Cloud::new(server, super::workflow(spec), &graph)
        .ranked_by(scheduler.clone())
        .since(Utc::now(), spec.time_factor);
    let results = crate::engine::run_with_devices(
        &graph, params, events, spec.seed, &*scheduler, &mut clock, &mut devices,
    );
    let done = settle(results, &devices, &scheduler)?;
    let clamp = super::Clamp::of(events.len(), done.results.experiments.len());
    Ok(Run { clamp, ..done })
}

/// The deployed policy, wrapped so it can be exchanged mid-run (S-157), and watching the
/// control file for a request to do so. Every cloud run gets one: with no request it delegates
/// to the deployed policy and nothing about the run differs, and it is what puts a policy name
/// on every task's row rather than only on a switched run's.
fn switchable(spec: &FacilitySpec) -> Result<Arc<Switching>, String> {
    let policy = Arc::new(Switching::new(super::policy(spec)?, &spec.scheduler));
    policy.watch(policy_file(), Duration::from_millis(crate::protocol::POLICY_POLL_MS));
    Ok(policy)
}

/// `POLICY_ENV` if the environment names one — which the generated `simlab` service does, at
/// the container's own path for the bind mount — otherwise the laptop's own.
fn policy_file() -> PathBuf {
    std::env::var(crate::protocol::POLICY_ENV)
        .unwrap_or_else(|_| crate::protocol::DEFAULT_POLICY_FILE.to_string())
        .into()
}

/// Is a fleet's server answering at `server` (S-129)? `Some(server)` only when it is, so a
/// caller can address it instead of bringing a second one up.
///
/// The BODY is checked, not the status: :8000 is a popular port and may be another repo's
/// (`lhandle` holds it here), and a bare 200 from something that is not a fleet server would
/// silently become the facility every operation is dispatched to — a whole run's metrics
/// produced by a stranger. `net/server`'s `/health` names itself, so that is what is read.
///
/// The timeout is short on purpose: this runs before every `cloud` run that did not name a
/// queue, and the answer when nothing is there must cost a moment, not a stall.
pub(super) fn listening(server: &str) -> Option<String> {
    let http = reqwest::blocking::Client::builder().timeout(HEALTH_PROBE).build().ok()?;
    let body = http.get(format!("{server}/health")).send().ok()?.text().ok()?;
    body.contains(HEALTH_SERVICE).then(|| server.to_string())
}

/// Long enough for a loopback container to answer, short enough to be nothing when it is.
const HEALTH_PROBE: std::time::Duration = std::time::Duration::from_millis(750);

/// What `net/server/src/api/routes` puts in its `/health` body. A fleet server says this and
/// an unrelated service on the same port does not.
const HEALTH_SERVICE: &str = "\"service\":\"server\"";

fn settle(results: Results, devices: &Cloud, scheduler: &Switching) -> Result<Run, String> {
    match devices.failure() {
        Some(why) => Err(why.to_string()),
        // `fleet` is the bring-up's to fill in: this function is handed a queue, and
        // whether anybody counted the containers behind it is not its business.
        // `floor` and `discovery` are set by `fidelity::run`, the only caller holding
        // the params and the demand they are computed against. `performed` is set HERE
        // and nowhere else: it needs the transport, and the transport does not survive
        // this function.
        None => {
            let performed = Some(super::Performed {
                by_devices: devices.performed(),
                visits: crate::engine::types::visits(&results.experiments),
            });
            // `silence` for the same reason and from the same place (S-146): both need the
            // transport, and both are absent from `Results` by construction.
            let silence = Some(super::Silence {
                timed_out: devices.timed_out(),
                submitted: devices.submitted(),
            });
            // `ranked` from the scheduler for the same reason: it is the wrapper's own record
            // of what ordered the run, and it does not survive this function either.
            let ranked = Ranked::of(scheduler);
            Ok(Run {
                results, clamp: None, fleet: None, floor: None, discovery: None, performed,
                silence, ranked,
            })
        }
    }
}

#[cfg(test)]
#[path = "queuetests.rs"]
mod tests;
