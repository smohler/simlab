mod classuse;
mod drift;
mod groups;
pub use drift::Drift;
mod metrics;
mod occupancy;
mod results;
mod timeline;

use crate::demand::DemandEvent;
use crate::graph::Graph;
use crate::parameters::Parameters;
use crate::paths::{self, Busy, Failure};
use crate::scheduler::Scheduler;
use crate::transport::{Clock, Devices, Local, Virtual};
use super::bounds::validate_bounds;
use super::core::{self, Setup};
use metrics::finalize_results;
use results::{build_results, collect_failures};
use super::types::{ClassUse, MetricSample, Outcome, Results, TypeUse};

/// Run the full simulation on the event core (rebuild slice 5b), on the clock every existing
/// caller expects: `Virtual`, which costs no wall time.
pub fn run(
    graph: &Graph,
    params: &Parameters,
    events: &[DemandEvent],
    seed: u64,
    scheduler: &dyn Scheduler,
) -> Results {
    run_with_clock(graph, params, events, seed, scheduler, &mut Virtual::default())
}

/// The same run, on a caller-chosen clock. The selection site is `fidelity::run`:
/// an in-process run has one clock and takes `Virtual`, and `--time-factor` is
/// inert there for that reason rather than because the flag means nothing.
pub fn run_with_clock(
    graph: &Graph,
    params: &Parameters,
    events: &[DemandEvent],
    seed: u64,
    scheduler: &dyn Scheduler,
    clock: &mut dyn Clock,
) -> Results {
    let mut busy = Busy::new(graph.nodes.len());
    let mut devices = Local::new(&mut busy);
    run_with_devices(graph, params, events, seed, scheduler, clock, &mut devices)
}

/// The same run against a caller-chosen TRANSPORT as well as a caller-chosen clock
/// (S-41b). The calendar belongs to `devices` (`Local` borrows the one `run_with_clock`
/// makes, and a `cloud` transport keeps its own prediction of the fleet), so the final
/// metrics read it back through `Devices::calendar`.
///
/// Since rebuild slice 5b this is the event core (`engine::core`): per-instrument queues,
/// routing when a step is ready, the rule's discipline when an instrument frees, and the
/// storage gate in simulated time. The old walk (`flight.rs`, `paths::Job`) is deleted.
#[allow(clippy::too_many_arguments)]
pub fn run_with_devices(
    graph: &Graph,
    params: &Parameters,
    events: &[DemandEvent],
    seed: u64,
    scheduler: &dyn Scheduler,
    clock: &mut dyn Clock,
    devices: &mut dyn Devices,
) -> Results {
    let setup = Setup::new(graph, params, events, seed);
    core::run(&setup, scheduler, devices, clock)
}

/// The run `run` makes, stopped once every instant up to `at` has run, as a [`core::Snapshot`]
/// (issue #79): continue it with `resume` (the same rule) or `resume_under` (another), any number
/// of times, each continuation a run of its own.
pub fn snapshot<'a>(graph: &'a Graph, params: &'a Parameters, events: &'a [DemandEvent], seed: u64, scheduler: &dyn Scheduler, at: f64) -> core::Snapshot<'a> {
    core::snapshot_at(&Setup::new(graph, params, events, seed), scheduler, at)
}

/// The run's `Results` over its finished experiments: every metric, and the inputs report of
/// the rule that RAN, from its own name and `needs` (rebuild slice 5b; it described
/// `params.scheduler_type` before, which a comparison need not have set to the rule it ran).
pub(super) fn results(experiments: Vec<Outcome>, run: (&Graph, &Parameters, &[DemandEvent]), rule: &dyn Scheduler, busy: &[f64]) -> Results {
    let (graph, params, events) = run;
    let mut results = finalize_results(experiments, params, graph, busy);
    results.inputs = crate::scheduler::inputs::report_for(rule.name(), rule.needs(), params, events);
    results
}
