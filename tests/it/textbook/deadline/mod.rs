//! Deadline and period rules: edf, dms, rms. Every scenario runs on [`LAB`], which has ONE
//! Single/Long instrument (`Incubator`), so incubation and measurement share it and the
//! random measurement placement (P9) has nothing to choose. The contest is always "who goes
//! when the Incubator frees", decided between visits that have ALREADY arrived there, so no
//! assertion depends on how a future engine handles the incubate-then-measure pair on one
//! instrument (Q3: whether the plate stays or goes back through storage).
//!
//! Timing in [`LAB`], read from today's timetable and stable across rules: a retrieval holds
//! the Hotel 4 min (2 min staging + 2 min processing), every hop is 0.5 min, a measurement is
//! the Incubator's own 10 min, the return to the Hotel 2 min.
//!
//! There is no deadline-met metric in `Results`; [`met`] computes it from the timetable:
//! an experiment meets its deadline when its last visit ends at or before it.

mod dms;
mod edf;
mod stepdue;
mod rms;

use crate::harness::Run;
use simlab::report::schedule::Row;

pub const LAB: &str = r#"
[lab]
name = "one incubator"
[transit]
within_bench = 0.5
between_benches = 0.5
[[bench]]
name = "A"
instruments = [
  { name = "Hotel",     capacity = "single", duration = "short", processing_time = 2.0 },
  { name = "Liquid",    capacity = "multi",  duration = "short", processing_time = 5.0 },
  { name = "Incubator", capacity = "single", duration = "long",  processing_time = 10.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

pub const INC: &str = "Incubator";

/// `experiment` with an absolute `deadline` (minutes), as the file declares it.
pub fn due(mut experiment: serde_json::Value, deadline: f64) -> serde_json::Value {
    experiment["deadline"] = deadline.into();
    experiment
}

/// The `n`th visit (0-based, in start order) `experiment` made to `instrument`.
pub fn visit<'a>(r: &'a Run, experiment: usize, instrument: &str, n: usize) -> &'a Row {
    let rows: Vec<&Row> = r.at(instrument).into_iter().filter(|v| v.experiment_id == experiment).collect();
    rows.get(n).copied().unwrap_or_else(|| panic!("experiment {experiment} has no visit {n} at {instrument}"))
}

/// When the blocker (experiment 0) frees the Incubator after its first step.
pub fn blocker_frees(r: &Run) -> f64 {
    visit(r, 0, INC, 0).end
}

/// Precondition: each of `experiments` had arrived at the Incubator for its first visit
/// there by `t`, i.e. it was waiting when the instrument freed.
pub fn waiting_at(r: &Run, experiments: &[usize], t: f64) {
    for &e in experiments {
        let arrive = visit(r, e, INC, 0).arrive;
        assert!(arrive <= t, "precondition: experiment {e} must be waiting at the Incubator by {t} (arrived {arrive})");
    }
}

/// Did `experiment` finish (leave its last instrument) by `deadline`?
pub fn met(r: &Run, experiment: usize, deadline: f64) -> bool {
    r.finish(experiment) <= deadline
}
