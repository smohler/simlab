// What the old walk's loop used (`print_progress`, `prune_history`, `ExperimentContext`,
// `spawn_job`/`step_job`/`finish_job`, `total_slots`) went with it in rebuild slice 5b. What is
// left: `build_outcome`, which the event core's record closes every experiment with. The
// per-experiment seed moved to `streams::experiment_seed` (behaviour-preserving), so the
// workload names a week's measurement as a run does; it is re-exported here at its old path.
use crate::demand::DemandEvent;
use crate::paths;
use super::types::Outcome;

pub use crate::streams::experiment_seed;

pub(super) fn build_outcome(event: &DemandEvent, arrival: f64, path: paths::ExperimentPath, copy: Option<u16>) -> Outcome {
    let finish = arrival + path.total_time;
    let backlog_time = (arrival - event.time).max(0.0);
    let priority = path.priority;
    Outcome {
        path,
        requested: event.time,
        arrival,
        finish,
        backlog_time,
        priority,
        entry: event.entry.as_ref().map(|e| e.index),
        copy,
    }
}
