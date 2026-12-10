//! The PLAN layer (rebuild slice 5b, ENGINE_PLAN 1.4): what each experiment needs (`dag`, `plan`,
//! `work`) and the output contract every report reads (`DotPath`, `ExperimentPath`), plus the
//! calendar of what happened (`calendar`). Execution is the event core's (`engine::core`).
//!
//! Deleted with the old walk in slice 5b: `job.rs`, `builder/`, `batch.rs`, `endpoints.rs`,
//! `visit.rs`, `trash.rs` and `helpers/` (and their walk-pinning tests). `STAGING_TIME` moved
//! here from `visit.rs`, unchanged.
pub mod calendar;
pub mod dag;
pub mod plan;
pub mod window;
pub mod work;

pub use dag::{DagStep, ExperimentDag, Spawned};
pub use calendar::Busy;
pub use window::Window;

/// Staging time: a plate rests visibly at storage before retrieval, part of every retrieve.
pub const STAGING_TIME: f64 = 2.0;

/// A node failure: the node goes down at `time` and recovers at `end`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Failure {
    pub node: usize,
    pub time: f64,
    pub end: f64,
    /// Reroute latency (S-73): `time` to the instant the alternate device actually
    /// STARTED the work, filled by the start that answered this failure
    /// (`engine::core` `Record::answered`). `None` when nothing answered it — the run
    /// ended, or the leg had no dispatch after the report.
    pub latency: Option<f64>,
}

/// Path of a single dot (plate/reagent) through the lab.
#[derive(Debug, Clone, serde::Serialize)]
pub struct DotPath {
    pub dot_id: usize,
    /// Which experiment this dot belongs to (S-102c). `dot_id` is per experiment, so
    /// the pair is what identifies a dot in a run — and every walk site holds a dot,
    /// which is why the id rides here rather than as a parameter on nine functions.
    pub experiment_id: usize,
    pub steps: Vec<usize>,
    pub arrivals: Vec<f64>,
    pub departures: Vec<f64>,
    pub measured: bool,
    pub trashed: bool,
    pub idle_time: f64,
    /// Per-visit wait, parallel to `arrivals`/`departures`; `idle_time` is its
    /// sum. Keeping the split is what lets occupancy know WHEN a node was
    /// actually occupied (`arrivals[i] + idles[i]` to `departures[i]`) instead of
    /// spreading one aggregate evenly over every visit.
    pub idles: Vec<f64>,
    /// Per-visit, parallel to `arrivals`: whether the visit is a Q3 PARK (the plate passing back
    /// through storage between two steps on one instrument). A park is overhead, not the plan's
    /// own work: `avg_complexity` leaves it out and `execution_efficiency` counts its time
    /// against efficiency like transit (rebuild slice 12, user ruling).
    pub parks: Vec<bool>,
    /// Wait for slower siblings to reach a converging node, summed over this dot's
    /// converging visits (S-161). Part of the gap between the previous departure and the
    /// stamped arrival; the rest of that gap is the dot's own travel, so
    /// `travel = (lifetime - standing) - sync_wait` on the drawn walk.
    ///
    /// Unlike `idle_time` this is BEFORE the arrival stamp. It is the batching cost more
    /// instruments can shrink, where travel is the topology's and cannot.
    pub sync_wait: f64,
    /// Minutes the plate waited for a step's declared release (`paths::window`, issue #24): the
    /// protocol's own wait ("image it again tomorrow at 06:00"), excused from execution time the
    /// way an incubation step's minutes would be service.
    #[serde(skip_serializing_if = "is_zero")]
    pub planned_wait: f64,
}

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

impl DotPath {
    /// Test-only stub: a dot with `n_steps` placeholder node visits, for
    /// exercising parked-job state (P5b-2b-i) without a full path build.
    #[cfg(test)]
    pub fn test_stub(dot_id: usize, n_steps: usize) -> Self {
        Self { steps: (0..n_steps).collect(), ..Self::new(0, dot_id, 0) }
    }

    /// A dot at its storage node, nothing visited yet. `pub(crate)` for the event core's record
    /// (rebuild slice 5a2), which builds the same paths the walk does.
    pub fn new(experiment_id: usize, dot_id: usize, storage: usize) -> Self {
        Self {
            dot_id,
            experiment_id,
            steps: vec![storage],
            arrivals: Vec::new(),
            departures: Vec::new(),
            measured: false,
            trashed: false,
            idle_time: 0.0,
            idles: Vec::new(),
            parks: Vec::new(),
            sync_wait: 0.0,
            planned_wait: 0.0,
        }
    }
}

/// An experiment: N dots fanning out through the lab.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ExperimentPath {
    pub experiment_id: usize,
    /// The experiment's priority LABEL (`DemandEvent::priority`), `None` when it has none.
    /// It was `classify_priority(samples, steps)`, a complexity bucket reported as a priority.
    pub priority: Option<u8>,
    pub dots: Vec<DotPath>,
    pub total_time: f64,
    pub total_idle_time: f64,
    /// The dots' `sync_wait` summed (S-161).
    pub total_sync_wait: f64,
    pub overhead_pct: f64,
    pub rerouted: bool,
    pub samples: usize,
    pub steps: usize,
    pub failures: Vec<Failure>,
}

impl ExperimentPath {
    /// The path the event core records (rebuild slice 5a2): its dots and failures, with every
    /// total (`total_time` from `t0`, idle, sync wait, overhead) computed exactly as the walk's.
    /// `shape` is the reported `(samples, steps)`.
    pub fn assemble(id: usize, priority: Option<u8>, shape: (usize, usize), dots: Vec<DotPath>, failures: (Vec<Failure>, bool), t0: f64) -> Self {
        let (failures, rerouted) = failures;
        WalkState { dots, rerouted, failures }.into_path(id, priority, shape.0, shape.1, t0)
    }
}

/// Mutable state accumulated during path construction.
struct WalkState {
    dots: Vec<DotPath>,
    rerouted: bool,
    failures: Vec<Failure>,
}

fn compute_completion_time(dots: &[DotPath], t0: f64) -> f64 {
    dots.iter()
        .map(|d| *d.departures.last().unwrap_or(&t0))
        .fold(t0, f64::max)
}

/// Time the dot spent standing at an instrument: arrival to departure, summed.
/// Includes the wait, so `standing - idle_time` is useful processing.
fn standing_time(dot: &DotPath) -> f64 {
    dot.arrivals
        .iter()
        .zip(dot.departures.iter())
        .map(|(a, d)| d - a)
        .sum()
}

/// Time the dot spent being parked: service minutes at storage between two steps on one
/// instrument. Overhead like transit, never processing.
fn park_time(dot: &DotPath) -> f64 {
    let visits = dot.arrivals.iter().zip(&dot.departures).zip(&dot.idles).zip(&dot.parks);
    visits.filter(|&(_, &park)| park).map(|(((a, d), idle), _)| (d - a - idle).max(0.0)).sum()
}

/// Non-useful share of the dot's EXECUTION time: from `t0`, the instant its experiment's first
/// plate started service, to the dot's last departure.
///
/// EXECUTING MEANS STARTED (user ruling, 2026-11-29). Every minute after `t0` that is not service
/// is overhead: transit, waiting for a turn at an instrument, waiting for converging siblings
/// (`sync_wait`), a Q3 park, and a sibling plate still waiting to be retrieved after the first
/// plate began. Only the wait before the experiment started at all is excused (the storage gate's
/// backlog and the first plate's wait for its first service), so a rule that admits wisely scores
/// well and one that admits everything and lets plates queue mid-experiment does not. Until this
/// ruling the metric deducted ALL instrument queueing and sync wait from both terms, which left
/// only transit as overhead: it read 96% on a light week and 94% on a saturated one where plates
/// waited ~145 min each for a turn (`tests/it/metrics/saturation.rs`). Waiting that precedes the
/// start is still reported, by `avg_backlog_time`; `avg_idle_time` reports all queueing.
///
/// Transit must stay in the denominator, the defect `tests/transitblind.rs` guards.
fn compute_dot_overhead(dot: &DotPath, t0: f64) -> f64 {
    let Some(&last) = dot.departures.last() else {
        return 0.0;
    };
    let active = last - t0 - dot.planned_wait;
    if active <= 0.0 {
        return 0.0;
    }
    let processing = (standing_time(dot) - dot.idle_time - park_time(dot)).max(0.0);
    ((active - processing).max(0.0) / active) * 100.0
}

/// The instant the experiment's first plate started service: `arrivals[i] + idles[i]` at its
/// earliest visit. Infinite for an experiment that never started (no dot has a visit).
fn experiment_start(dots: &[DotPath]) -> f64 {
    let first = |d: &DotPath| Some(d.arrivals.first()? + d.idles.first()?);
    dots.iter().filter_map(first).fold(f64::INFINITY, f64::min)
}

/// The walk's two waits: queueing at an already-booked node, and standing still for a
/// converging group's slowest sibling.
fn total_waits(dots: &[DotPath]) -> (f64, f64) {
    (dots.iter().map(|d| d.idle_time).sum(), dots.iter().map(|d| d.sync_wait).sum())
}

fn compute_overhead_pct(dots: &[DotPath]) -> f64 {
    if dots.is_empty() {
        return 0.0;
    }
    let t0 = experiment_start(dots);
    let dot_overheads: Vec<f64> = dots.iter().map(|d| compute_dot_overhead(d, t0)).collect();
    dot_overheads.iter().sum::<f64>() / dot_overheads.len() as f64
}

impl WalkState {
    fn into_path(
        self,
        id: usize,
        priority: Option<u8>,
        samples: usize,
        steps: usize,
        t0: f64,
    ) -> ExperimentPath {
        let total_time = compute_completion_time(&self.dots, t0) - t0;
        let (total_idle_time, total_sync_wait) = total_waits(&self.dots);
        let overhead_pct = compute_overhead_pct(&self.dots);
        ExperimentPath {
            experiment_id: id,
            priority,
            dots: self.dots,
            total_time,
            total_idle_time,
            total_sync_wait,
            overhead_pct,
            rerouted: self.rerouted,
            samples,
            steps,
            failures: self.failures,
        }
    }
}

#[cfg(test)]
mod tests;
