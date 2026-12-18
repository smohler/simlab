//! Days planned before they run (the timetable is `planning::Timetable`).
//!
//! - [`record`]: any rule, run as itself, with the timetable its run produced written down;
//!   [`plan_day`] is "plan the day with rule X": a run of X with no failures, recorded.

pub mod record;

pub use record::{key_of, Recorder};

use super::Scheduler;
use crate::demand::DemandEvent;
use crate::graph::Graph;
use crate::parameters::Parameters;
use crate::planning::Timetable;

/// The timetable `rule` gives the day of `events` on `graph`: its run with seed `seed` and no
/// failures (no drawn failures, refusals or breakdowns), recorded.
pub fn plan_day(graph: &Graph, params: &Parameters, events: &[DemandEvent], seed: u64, rule: &dyn Scheduler) -> Timetable {
    let (graph, params) = failure_free(graph, params);
    let recorder = Recorder::new(rule);
    crate::engine::run(&graph, &params, events, seed, &recorder);
    recorder.timetable()
}

/// `graph` and `params` with every failure off: the run's rate, and each instrument's own rate
/// and calendar breakdowns.
pub(crate) fn failure_free(graph: &Graph, params: &Parameters) -> (Graph, Parameters) {
    let mut graph = graph.clone();
    for node in &mut graph.nodes {
        (node.ops.fail_rate, node.ops.mtbf) = (Some(0.0), None);
    }
    (graph, Parameters { fail_rate: 0.0, ..params.clone() })
}
