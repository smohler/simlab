//! The priced rules, each through the full engine: prw orders a queue by the experiment's
//! remaining work, each minute priced by how congested its pool is (`scheduler/priced/`); ewr
//! also routes each step where inserting it costs least, and ldr by the delay that reaches an
//! experiment's result and lasts.
//!
//! Every lab here has zero transit and constant instrument times; experiment files say
//! `"measure": []`, so an experiment is its retrievals, its declared steps and its returns.
//! A retrieval is `STAGING_TIME` 2 + the hotel's own time.

mod ewr;
mod ldr;
mod prw;

use crate::harness::{Run, run_with};

/// `rule` on `lab` with `experiments` (JSON values), admission out of the way.
pub fn run(rule: &str, lab: &str, experiments: Vec<serde_json::Value>) -> Run {
    run_with(rule, lab, &crate::harness::file(experiments), crate::harness::SEED, |p, _| p.storage_capacity = 500)
}

/// A one-plate experiment of `steps` `(kind, minutes)` in a chain, submitted at `submit`, measured never.
pub fn chain(submit: f64, steps: &[(&str, f64)]) -> serde_json::Value {
    let mut e = crate::harness::chain(submit, steps);
    e["measure"] = serde_json::json!([]);
    e
}

/// Every visit as `(experiment, instrument, start, end)`, in a fixed order: what two runs are
/// compared on.
pub fn timetable(r: &Run) -> Vec<(usize, String, f64, f64)> {
    let mut v: Vec<(usize, String, f64, f64)> = r.rows.iter().map(|x| (x.experiment_id, x.instrument.clone().unwrap_or_default(), x.start, x.end)).collect();
    v.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)).then(a.1.cmp(&b.1)).then(a.3.total_cmp(&b.3)));
    v
}
