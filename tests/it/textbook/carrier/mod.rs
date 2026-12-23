//! The carrier rules, each through the full engine on a declared lab with `[[carrier]]`: ucf
//! orders the moves waiting for a carrier, car routes and places storage with the carriers in view
//! (`scheduler/carrier/`).
//!
//! Experiment files say `"measure": []`, so an experiment is its retrieval, its declared steps
//! and its return. A retrieval is `STAGING_TIME` 2 + the Store's own 1 minute.

mod car;
mod mixed;
mod mixedsame;
mod ucf;

use crate::harness::{run_with, Run};

/// `rule` on `lab` with `experiments` (JSON values), admission out of the way.
pub fn run(rule: &str, lab: &str, experiments: Vec<serde_json::Value>) -> Run {
    run_with(rule, lab, &crate::harness::file(experiments), crate::harness::SEED, |p, _| p.storage_capacity = 500)
}

/// A one-plate experiment of `steps` `(kind, minutes)` in a chain, submitted at 0, measured never.
pub fn chain(steps: &[(&str, f64)]) -> serde_json::Value {
    let mut e = crate::harness::chain(0.0, steps);
    e["measure"] = serde_json::json!([]);
    e
}

/// Every start at instrument `name`, as `(experiment, start)`, in start order.
pub fn starts(r: &Run, name: &str) -> Vec<(usize, f64)> {
    let mut v: Vec<(usize, f64)> = r.rows.iter().filter(|x| x.instrument.as_deref() == Some(name)).map(|x| (x.experiment_id, x.start)).collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    v
}

/// `rule`, a rule of the test's own, on `lab` with `experiments`, admission out of the way.
pub fn run_rule(rule: &dyn simlab::scheduler::Scheduler, lab: &str, experiments: Vec<serde_json::Value>) -> Run {
    let mut p = crate::harness::params("fcfs");
    let manifest = lab_manifest::parse(lab).unwrap_or_else(|e| panic!("lab: {e}"));
    let (graph, events) = simlab::protocol::scenario(&mut p, &crate::harness::file(experiments), Some(&manifest), crate::harness::SEED).expect("scenario");
    p.storage_capacity = 500;
    let results = simlab::engine::run(&graph, &p, &events, crate::harness::SEED, rule);
    let rows = simlab::report::schedule::rows(&results, &graph);
    Run { graph, results, rows }
}
