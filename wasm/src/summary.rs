//! The analysis worker's entry: one run, answered as its headline figures only.
//!
//! `simulate` / `simulate_lab` return the whole run — the graph and every plate's recorded
//! visits — because the page animates it. A batch (all 30 rules, a lever table, a sweep) only
//! reads a handful of numbers per run, and the full JSON is megabytes at a screen-sized week
//! (`computeroute.ts` measured 1.8 MB at 900 experiments of 3 plates x 5 rounds), so parsing it
//! thirty times would cost more than the runs. This runs exactly what those two run, with the
//! same params, lab and seed, and serializes only `Summary`.
//!
//! A refusal is `{"error": "..."}`, never a panic, for BOTH layouts: a worker that panics is
//! dead for every batch after it, where `simulate` only loses the one frame.
//!
//! An experiment file in force IS the week (`--experiments`), so it is part of a run's
//! configuration here as it is in `simulate_experiments`: empty means generated work.

use simlab::{demand, engine, graph, labweek, parameters, protocol, scheduler};
use wasm_bindgen::prelude::*;

use crate::lab::{error, manifest};

/// The figures a comparison reads, as `engine::Results` holds them (percentages are 0-100).
#[derive(serde::Serialize)]
struct Summary {
    total: usize,
    completed: usize,
    rerouted: usize,
    avg_time: f64,
    avg_idle_time: f64,
    avg_backlog_time: f64,
    /// Submission to finish, the gate's wait included: what the rule ranking orders by.
    avg_result_time: f64,
    execution_efficiency: f64,
    facility_utilization: f64,
    system_efficiency: f64,
    total_instruments: usize,
    class_use: Vec<engine::ClassUse>,
    /// Busy share per instrument type, on a lab that types its instruments (`Results.type_use`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    type_use: Vec<engine::TypeUse>,
    /// Each finished experiment's minutes from submission to result, as the Start view's answer
    /// draws their spread: a few thousand numbers, not the run's megabytes of visits.
    result_times: Vec<f64>,
    /// The lab's one-batch cells (`Graph::one_batch_cells`): where a rule decides only the next
    /// batch and its copy. Empty for most labs.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    one_batch_cells: Vec<String>,
}

impl From<(&graph::Graph, &engine::Results)> for Summary {
    fn from((g, r): (&graph::Graph, &engine::Results)) -> Self {
        Summary {
            total: r.total,
            completed: r.completed,
            rerouted: r.rerouted,
            avg_time: r.avg_time,
            avg_idle_time: r.avg_idle_time,
            avg_backlog_time: r.avg_backlog_time,
            avg_result_time: r.avg_result_time,
            execution_efficiency: r.execution_efficiency,
            facility_utilization: r.facility_utilization,
            system_efficiency: r.system_efficiency,
            total_instruments: r.total_instruments,
            class_use: r.class_use.clone(),
            type_use: r.type_use.clone(),
            result_times: r.experiments.iter().filter(|e| e.finish.is_finite() && e.finish >= e.requested).map(|e| e.finish - e.requested).collect(),
            one_batch_cells: g.one_batch_cells(),
        }
    }
}

/// Run once and answer the headline figures. An empty `lab_json` runs the random layout the
/// params describe; otherwise it is a declared lab in the page's JSON, as `simulate_lab` takes.
/// A non-empty `experiments_json` is an experiment file, run as `simulate_experiments` runs it.
#[wasm_bindgen]
pub fn summarize(params_json: &str, lab_json: &str, experiments_json: &str, seed: u64) -> String {
    match run(params_json, lab_json, experiments_json, seed) {
        Ok((g, r)) => serde_json::to_string(&Summary::from((&g, &r))).expect("a summary serializes"),
        Err(why) => error(&why),
    }
}

type Scenario = (graph::Graph, Vec<demand::DemandEvent>);

fn run(params_json: &str, lab_json: &str, experiments: &str, seed: u64) -> Result<(graph::Graph, engine::Results), String> {
    let mut params = crate::lab::params(params_json)?;
    let (g, events) = scenario(&mut params, lab_json, experiments, seed)?;
    let sched = scheduler::try_from_name(&params.scheduler_type)?;
    let r = engine::run(&g, &params, &events, seed, &*sched);
    Ok((g, r))
}

fn scenario(params: &mut parameters::Parameters, lab_json: &str, experiments: &str, seed: u64) -> Result<Scenario, String> {
    let lab = if lab_json.trim().is_empty() { None } else { Some(manifest(lab_json)?) };
    if !experiments.trim().is_empty() {
        return protocol::scenario(params, experiments, lab.as_ref(), seed);
    }
    match lab {
        Some(m) => labweek::scenario(&m, params, seed),
        None => params.validate().and_then(|()| labweek::check_layout(params)).map(|()| (graph::Graph::build(params), demand::generate(params, seed))),
    }
}
