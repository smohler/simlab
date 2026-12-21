//! (Moved from `src/sim/engine/fidelity/` to `src/fidelity/` at refactor phase 5 (crates 5):
//! host orchestration, not engine. The move was behaviour-preserving.)
//!
//! WHERE a simulation actually runs, chosen at the last possible moment.
//!
//! **Two values, not three (S-31).** `Local` is the in-process engine —
//! `engine::run`, unchanged, unconditionally compiled, on the default path.
//! `Cloud` hands the same demand to the `netbridge` subprocess over a JSON
//! boundary (`bridge.rs`), which brings up the container fleet. That boundary is
//! the whole point: `simlab` links no axum, nats or reqwest, so it cannot
//! accidentally become a networked binary.
//!
//! The axis used to read `memory|local|docker`, where `memory` was in-process and
//! `local` was "spawn the bridge but don't containerize". That middle value was
//! never a level of fidelity, only a level of *autonomy*: it asked net/ to
//! re-simulate the run in one process, which is the role S-20..S-27 deleted. The
//! guest already refuses it (`net/bridge/src/main.rs` exits on a missing
//! `--docker`), so `memory` became `Local` and `docker` became `Cloud` — the honest
//! pair, one process or one fleet.
//!
//! Re-exported as `simlab::fidelity` (`lib.rs`), and it lives under
//! `sim/engine/` rather than a new `src/fidelity/` because `src/` is at its
//! subfolder budget and the executor already lives here.

mod bridge;
pub mod checkout;
pub mod census;
pub mod deploy;
pub mod host;
pub mod logs;
#[cfg(feature = "cloud")]
mod queue;
mod report;
mod teardown;

#[cfg(test)]
mod tests;

use crate::demand::DemandEvent;
use crate::parameters::Parameters;
use crate::protocol::FacilitySpec;
use crate::engine::Results;

pub use teardown::release;
pub use bridge::{BRIDGE_BIN, BRIDGE_ENV, DEMAND_FILE, FACILITY_FILE, Record};
pub use report::{Clamp, Floor, Performed, Ranked, Run, Silence};
pub use crate::protocol::{DEFAULT_POLL_INTERVAL_MS, QUEUE_ENV};

/// Serializes every test that touches the process-global fleet environment (S-182): this var,
/// `SIMLAB_BRIDGE`, and the :8000 listener. Beside the var it protects, and crate-visible
/// because the tests that write it live in two modules that cannot see each other's privates.
///
/// The bug that put it here: `serverlib::simulate`'s cloud test set `SIMLAB_QUEUE` to its own
/// stub without holding `fidelity::stubtests`'s lock, so interleaved with
/// `a_failed_cloud_run_still_takes_the_fleet_down` that test ADOPTED the stub queue, never took
/// the bring-up path whose failure it exists to assert, and returned `Ok` where it wanted `Err`.
/// Order-dependent, therefore green whenever it ran alone.
///
/// One lock per test binary is all that is needed: each crate's unit tests run in their own
/// process, and only the host's (`fidelity` and `serverlib`) write this environment, so the lock
/// lives here, with the code that owns it (moved from `protocol` in crates phase 1).
#[cfg(test)]
pub(crate) static FLEET_ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The two `--fidelity` values, in the order the error message lists them.
pub const NAMES: [&str; 2] = ["local", "cloud"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fidelity {
    #[default]
    Local,
    Cloud,
}

impl Fidelity {
    pub fn name(self) -> &'static str {
        match self {
            Fidelity::Local => NAMES[0],
            Fidelity::Cloud => NAMES[1],
        }
    }
}

/// Deliberately NOT `scheduler::from_name`'s silent fallback: a mistyped fidelity
/// that quietly ran in-memory would make every distributed finding
/// unattributable, so an unknown value is named and refused.
pub fn parse(s: &str) -> Result<Fidelity, String> {
    match s {
        "local" => Ok(Fidelity::Local),
        "cloud" => Ok(Fidelity::Cloud),
        _ => Err(format!("unknown fidelity '{s}'; valid values: {}", NAMES.join(", "))),
    }
}

/// `Parameters` + the CLI-side values the host owns (seed, the two clocks) to the
/// wire spec. Lives here, not in `protocol.rs`, because this is the only module
/// that knows a run can leave the process.
///
/// `node_type_ratios` is positional over the six class slots — storage, Single/Long,
/// Multi/Short, Multi/Long, trash, Single/Short (`Parameters::node_types`), the last laid
/// out only when it has a share. It is not informational (T-237): without it the far side must
/// assume the default mix, so any other mix silently builds a facility nobody asked
/// for. Per-slot means used to travel beside it so the guest's own re-enactment had
/// a duration to hold; that re-enactment is gone (S-21..S-23) and real per-operation
/// durations reach the devices through the transport (S-38).
pub fn spec(p: &Parameters, seed: u64, time_factor: f64, time_budget_secs: u64) -> FacilitySpec {
    FacilitySpec {
        bpa_num: p.bpa_num, ipb_num: p.ipb_num, dist_balance: p.dist_balance,
        storage_capacity: p.storage_capacity, fail_rate: p.fail_rate,
        downtime: p.downtime, sim_duration: p.duration(),
        seed, time_factor, time_budget_secs,
        node_type_ratios: p.node_type_ratios,
        class_mix: p.class_mix,
        poll_interval_ms: polling(p, time_factor),
        scheduler: p.scheduler_type.clone(),
    }
}

/// One run is one workflow, named by its POLICY and its seed (S-104a) so two runs against
/// the same fleet cannot collide on task ids — and so every task id and every stamp row in
/// Postgres says which policy produced it. The seed alone could not distinguish two
/// deployments differing only in scheduler, which is the comparison E6 exists to make.
///
/// Here rather than in `queue` since S-107a: the log archive is stored under this id and
/// read back by it, and reading is not gated on the `cloud` transport — the rows outlive
/// the fleet, and a build that cannot address a fleet can still read what one wrote.
/// `net/bridge`'s `input::workflow` spells it the same way and MUST keep doing so.
pub fn workflow(spec: &FacilitySpec) -> String {
    format!("simtile-{}-{}", spec.scheduler, spec.seed)
}

/// The deployed policy, resolved through the HOST registry (S-104a): the same `Scheduler`
/// trait objects the local run ranks with, never a second implementation. The container
/// ranks nothing — it executes the operation it is handed — so there is one policy per run
/// and this is where it comes from.
///
/// `try_from_name`, not `from_name`: the latter falls back to fcfs in silence, so a
/// typo'd `--scheduler` would deploy a fleet whose artifact names one policy and whose
/// assignment order is another's — and every metric would still look plausible.
pub fn policy(spec: &FacilitySpec) -> Result<Box<dyn crate::scheduler::Scheduler>, String> {
    crate::scheduler::try_from_name(&spec.scheduler)
}

/// The fleet's poll interval in SIMULATED minutes, reported only when it exceeds the
/// shortest operation this facility models (S-119). Past that point the run measures the
/// transport: at `time_factor` 1 a 1000 ms interval is 1000 simulated minutes of idle per
/// operation, and "Avg idle time 700.0 min" was indistinguishable from a congested lab.
///
/// `None` for a local run, which has no wire, and for a non-positive factor.
pub fn floor(params: &Parameters, spec: &FacilitySpec) -> Option<Floor> {
    if spec.time_factor <= 0.0 || spec.time_factor.is_nan() {
        return None;
    }
    let minutes = spec.poll_interval_ms as f64 / spec.time_factor;
    let shortest = shortest_operation(params);
    (minutes > shortest).then_some(Floor { minutes, shortest })
}

/// What the fleet's devices are told to wait between asking for work (S-184): the shortest
/// operation this facility models, in REAL milliseconds. [`floor`] above exists to report an
/// interval longer than that, and until now nothing chose one that avoided it — the interval was
/// the 1000 ms default at every factor, and MEASURED on a live 2x5 fleet at `--time-factor 20` it
/// cost 1102.9 ms of queue dwell per task and 279.0s of a 272.5s run.
///
/// Clamped both ways, and `as u64` saturates so a NaN or infinite factor lands inside the clamp
/// rather than wrapping. A run whose factor is too low to fit the floor still gets [`floor`]'s
/// note — that is the honest answer there, and it already says to raise the factor.
///
/// This puts the DEPLOYED interval behind `--time-factor`, which the deploy and the run must
/// therefore be given alike. That is not a new rule: the factor is baked into the containers and
/// every duration already diverges when the two disagree (cloud.md BLOCKER D). What is new is one
/// more symptom of that same mismatch — [`floor`] then prices this run's assumed interval rather
/// than the one the fleet is polling at. MEASURED: fleet deployed at 20 (so 100 ms), run left at
/// the default factor, and the note said 50.0 simulated minutes where the truth was 100.0.
fn polling(p: &Parameters, time_factor: f64) -> u64 {
    let real_ms = shortest_operation(p) * time_factor;
    (real_ms as u64).clamp(crate::protocol::MIN_POLL_INTERVAL_MS, DEFAULT_POLL_INTERVAL_MS)
}

/// The quickest instrument this facility has, by mean: the poll interval is charged per
/// operation, so the shortest one is where it bites first. Single/Short counts only when the
/// layout holds it (a share above 0).
fn shortest_operation(p: &Parameters) -> f64 {
    let reader = (p.node_type_ratios[crate::parameters::SINGLE_SHORT_SHARE] > 0.0).then_some(&p.single_short_time);
    [&p.storage_time, &p.single_long_time, &p.multi_short_time, &p.multi_long_time].into_iter().chain(reader)
        .map(|d| d.mean())
        .fold(f64::INFINITY, f64::min)
}

/// The one seam. `Local` is the untouched engine; `Cloud` goes over the wire.
pub fn run(
    params: &Parameters,
    events: &[DemandEvent],
    fidelity: Fidelity,
    spec: &FacilitySpec,
) -> Result<Run, String> {
    match fidelity {
        Fidelity::Local => Ok(Run {
            results: local(params, events, spec.seed),
            clamp: None,
            fleet: None,
            floor: None,
            discovery: None,
            performed: None,
            silence: None,
            ranked: None,
        }),
        // `clamp` is NOT set here: the budget is a deadline the clock enforces mid-run
        // (S-114), so what it cost is only knowable once the run is over — `queue::run`
        // fills it in, on both the adopted-fleet and the brought-up-fleet paths.
        Fidelity::Cloud => cloud(params, events, spec).map(|r| Run {
            floor: floor(params, spec),
            discovery: discovery(params, admitted(events, r.clamp), spec.seed, &r.results),
            ..r
        }),
    }
}

/// The demand the run actually admitted. A clamped run's in-process twin has to be paired on
/// the same PREFIX (S-114) — admission is in arrival order, so that is what a prefix is —
/// otherwise the discovery cost below is a difference between two different runs.
fn admitted(events: &[DemandEvent], clamp: Option<Clamp>) -> &[DemandEvent] {
    &events[..clamp.map_or(events.len(), |c| c.run)]
}

/// Discovery cost (S-74): what the fleet's reroute latency carries that an in-process
/// reroute does not. The local half is structural — the hop to the alternate and the
/// queue there — and cancels, leaving the part the transport spent FINDING OUT the
/// device was down: patience expiring, the next poll landing.
///
/// Paired on the same seed and the same demand, the way E4's direction claim is
/// (`tests/fleet/direction.rs`), because the two arms draw their own failures.
///
/// ponytail: the twin is a second in-process run — ~0.05 s against a fleet run's
/// minutes, and cheaper than carrying a second set of stamps over the wire.
fn discovery(
    params: &Parameters,
    events: &[DemandEvent],
    seed: u64,
    measured: &Results,
) -> Option<f64> {
    let cloud = measured.avg_reroute_latency()?;
    let twin = local(params, events, seed).avg_reroute_latency()?;
    Some(cloud - twin)
}

/// The `cloud` arm: the real engine over the real fleet (S-41c). A fleet that is already
/// listening is addressed and LEFT UP; when there is none, `bridge` brings one up (S-52b),
/// reads its fleet report, runs the engine over the queue it published, and takes it down
/// after.
#[cfg(feature = "cloud")]
fn cloud(
    params: &Parameters,
    events: &[DemandEvent],
    spec: &FacilitySpec,
) -> Result<Run, String> {
    match deployed() {
        Some(server) => queue::run(params, events, spec, server),
        None => bridge::run(params, events, spec),
    }
}

/// The fleet this run should address, if one is up already (S-129).
///
/// `QUEUE_ENV` first: the explicit answer, and the only one that can name a fleet off this
/// host. Then a PROBE of the port the generated fleet publishes, because the served binary
/// cannot be told any other way — a browser `cloud` run cannot set an environment variable
/// on the process serving it, so without this the fleet the Deploy tab just deployed is
/// ignored, a second one is built (which cannot even bind 8000, the first one holds it), and
/// the drop guard tears down whatever came up. `None` means there is nothing there.
///
/// The note is printed HERE rather than beside `warn_inert_failure_rate` (S-122): that one
/// keys on `QUEUE_ENV` before the run starts, and a probe-discovered fleet is exactly the
/// case it cannot see, while carrying the same fact — the devices draw failures from the
/// rate their images were built with.
#[cfg(feature = "cloud")]
fn deployed() -> Option<String> {
    if let Ok(server) = std::env::var(QUEUE_ENV) {
        return Some(server);
    }
    let found = queue::listening(bridge::DEFAULT_QUEUE)?;
    crate::journal::say(format!(
        "Note: a fleet is already listening at {found}; addressing it and leaving it up. Its \
         devices draw failures from the FAIL_RATE they were BUILT with, not this run's fail_rate"
    ));
    Some(found)
}

#[cfg(not(feature = "cloud"))]
fn cloud(
    params: &Parameters,
    events: &[DemandEvent],
    spec: &FacilitySpec,
) -> Result<Run, String> {
    bridge::run(params, events, spec)
}

/// The in-process path, byte-for-byte the call every existing caller already
/// makes. No `cfg`, no feature: the default build has exactly one engine.
///
/// The clock is chosen HERE, and it is `Virtual`: one process has one clock, so
/// `spec.time_factor` has nothing to scale and is deliberately not read. That is
/// the fact `warn_inert_clocks` reports. The `Cloud` arm carries `time_factor`
/// over the wire in `FacilitySpec`, which is what makes the flag mean something
/// there and only there.
fn local(params: &Parameters, events: &[DemandEvent], seed: u64) -> Results {
    let graph = crate::graph::Graph::build(params);
    let scheduler = crate::scheduler::from_name(&params.scheduler_type);
    let mut clock = crate::transport::Virtual::default();
    crate::engine::run_with_clock(&graph, params, events, seed, &*scheduler, &mut clock)
}
