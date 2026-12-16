//! Shared helpers for the integration suites. One way to run: a declared lab (TOML) on a
//! declared experiment file (JSON) through the FULL engine, the same steps
//! `simlab --lab L --experiments E` takes (`protocol::scenario`, then `engine::run`), and
//! the per-visit timetable read back (`report::schedule::rows`).
//!
//! The textbook suites (`crate::textbook`) assert on that timetable — who started when, on
//! which instrument — never on a scheduler's internal state and never on "two rules differ".
//!
//! Facts every scenario relies on:
//! - Experiment ids are reassigned in ARRIVAL order (`demand::finalize`, a stable sort), so
//!   ties keep file order: list a file in submit order and the ids are the file indices.
//! - A step's declared `duration > 0` is honoured literally on ANY instrument. Omit it (or
//!   give 0) when the instrument's own `processing_time` must decide, e.g. slow vs fast.
//! - Every experiment is wrapped: retrieve from storage, the declared steps, a measurement
//!   (Single/Long, the SAME pool as `incubate`), then the return to storage.
//! - `params` turns failures and random disposal off, so a run is deterministic per seed.

#![allow(dead_code)] // each suite uses a subset

use simlab::demand::DemandEvent;
use simlab::engine::{self, Results};
use simlab::graph::Graph;
use simlab::parameters::Parameters;
use simlab::report::schedule::{self, Row};
use simlab::{protocol, scheduler};

pub const SEED: u64 = 42;

/// A finished run and its timetable.
pub struct Run {
    pub graph: Graph,
    pub results: Results,
    pub rows: Vec<Row>,
}

/// The default parameters staffed round the clock: what every test not about staffed hours was
/// written against before the default became a working day (08:00 to 18:00), so it keeps meaning
/// what it meant. A test of the hours sets them itself.
pub fn round_the_clock() -> Parameters {
    Parameters { open_hour: 0.0, close_hour: 24.0, ..Parameters::default() }
}

/// Parameters for a deterministic run of `rule`: no failures, no random disposal, and staffed
/// round the clock, which every timetable worked out by hand here assumes (the default became a
/// working day, 08:00 to 18:00; a test of staffed hours sets its own).
pub fn params(rule: &str) -> Parameters {
    Parameters { scheduler_type: rule.to_string(), fail_rate: 0.0, trash_probability: 0.0, ..round_the_clock() }
}

/// Run `rule` on `lab` (TOML) and `experiments` (JSON) at [`SEED`].
pub fn run(rule: &str, lab: &str, experiments: &str) -> Run {
    run_with(rule, lab, experiments, SEED, |_, _| {})
}

/// [`run`] with a seed, and a hook to set labels (tickets, period, ...) and parameters
/// (storage capacity, ...) on the events and the parameters after they are built.
///
/// The file is loaded exactly as the front ends load it, but for `fcfs`, a rule that ranks on
/// no label: a front end refuses a file lacking an input its rule needs
/// (`scheduler::inputs::check`), and the hook may be what supplies it. The SAME check then
/// runs for `rule` on the events the hook left, so a scenario that neither declares nor sets an
/// input its rule REQUIRES panics here instead of running on a stand-in. A label the rule only
/// reads when present (mlfq's priority, sjf's service time) can still be missing; the run then
/// lists the stand-in in `results.inputs`.
pub fn run_with(rule: &str, lab: &str, experiments: &str, seed: u64, tweak: impl FnOnce(&mut Parameters, &mut [DemandEvent])) -> Run {
    let mut p = params("fcfs");
    let manifest = lab_manifest::parse(lab).unwrap_or_else(|e| panic!("lab: {e}"));
    let (graph, mut events) = protocol::scenario(&mut p, experiments, Some(&manifest), seed).unwrap_or_else(|e| panic!("scenario: {e}"));
    p.scheduler_type = rule.to_string();
    tweak(&mut p, &mut events);
    scheduler::inputs::check(rule, &events).unwrap_or_else(|e| panic!("inputs: {e}"));
    let results = engine::run(&graph, &p, &events, seed, &*scheduler::from_name(rule));
    let rows = schedule::rows(&results, &graph);
    Run { graph, results, rows }
}

impl Run {
    /// Every visit to the instrument named `name`, in start order.
    pub fn at(&self, name: &str) -> Vec<&Row> {
        let mut v: Vec<&Row> = self.rows.iter().filter(|r| r.instrument.as_deref() == Some(name)).collect();
        assert!(!v.is_empty(), "no visit to an instrument named {name:?}");
        v.sort_by(|a, b| a.start.total_cmp(&b.start));
        v
    }

    /// Experiment ids in the order they started on `name` (one entry per visit).
    pub fn order_at(&self, name: &str) -> Vec<usize> {
        self.at(name).iter().map(|r| r.experiment_id).collect()
    }

    /// When `experiment` first started on `name`.
    pub fn start(&self, experiment: usize, name: &str) -> f64 {
        let row = self.at(name).into_iter().find(|r| r.experiment_id == experiment);
        row.unwrap_or_else(|| panic!("experiment {experiment} never visited {name:?}")).start
    }

    /// When `experiment` left its last instrument.
    pub fn finish(&self, experiment: usize) -> f64 {
        self.of(experiment).iter().map(|r| r.end).fold(f64::NEG_INFINITY, f64::max)
    }

    /// Every visit `experiment` made, in time order.
    pub fn of(&self, experiment: usize) -> Vec<&Row> {
        let mut v: Vec<&Row> = self.rows.iter().filter(|r| r.experiment_id == experiment).collect();
        assert!(!v.is_empty(), "experiment {experiment} has no visits");
        v.sort_by(|a, b| a.start.total_cmp(&b.start));
        v
    }

    /// The instruments `experiment` used, by name, in time order.
    pub fn path(&self, experiment: usize) -> Vec<String> {
        self.of(experiment).iter().map(|r| r.instrument.clone().unwrap_or_default()).collect()
    }
}

/// A one-sample experiment that runs `steps` in a chain: `(kind, minutes)`, where 0 minutes
/// means "the instrument's own processing_time".
pub fn chain(submit: f64, steps: &[(&str, f64)]) -> serde_json::Value {
    let steps: Vec<serde_json::Value> = steps
        .iter()
        .enumerate()
        .map(|(i, (kind, d))| {
            let deps: Vec<usize> = if i == 0 { vec![] } else { vec![i - 1] };
            serde_json::json!({ "kind": kind, "samples": [0], "deps": deps, "duration": d })
        })
        .collect();
    serde_json::json!({ "samples": 1, "submit_time": submit, "steps": steps })
}

/// An experiments file holding `experiments`.
pub fn file(experiments: Vec<serde_json::Value>) -> String {
    serde_json::json!({ "experiments": experiments }).to_string()
}
