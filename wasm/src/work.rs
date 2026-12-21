//! The Work sheet's entries: the dependency graphs the engine really draws, a submitted
//! experiment file run (and described) as `--experiments` runs it, and the generated week
//! saved as such a file.
//!
//! `lab_json` is the page's declared lab, or empty for the random layout. Every entry
//! answers a refusal as `{"error": "..."}`, like `lab.rs`: a file is something a person
//! picked off their disk, and a bad one has to read as a message, not a crashed tab.

use simlab::demand::DemandEvent;
use simlab::paths::DagStep;
use simlab::paths::plan::measured;
use simlab::protocol::{self, export};
use simlab::{demand, engine, graph, labweek, parameters, scheduler};
use wasm_bindgen::prelude::*;

use crate::types::serialize;
use crate::lab::{error, manifest, params};

fn lab(json: &str) -> Result<Option<lab_manifest::Manifest>, String> {
    if json.trim().is_empty() { Ok(None) } else { manifest(json).map(Some) }
}

fn answer(out: Result<serde_json::Value, String>) -> String {
    out.map(|v| v.to_string()).unwrap_or_else(|why| error(&why))
}

/// The week a run would generate: on a declared lab its plans drawn from the parameters and seed, exactly as `simulate_lab` runs them; on the random layout refused where
/// `simulate` would refuse. Each generated measurement is named as the run names it
/// (`paths::plan::measured`, #130), so on a lab that names its measuring types the preview
/// draws it on their class, not on Single/Long.
fn week(p: &mut parameters::Parameters, lab_json: &str, seed: u64) -> Result<Vec<DemandEvent>, String> {
    facility_week(p, lab_json, seed).map(|(g, events)| measured::name_week(&events, &g, p, seed))
}

/// [`week`] with the facility it was drawn for, which a saved file restates its times against.
fn facility_week(p: &mut parameters::Parameters, lab_json: &str, seed: u64) -> Result<(graph::Graph, Vec<DemandEvent>), String> {
    match lab(lab_json)? {
        Some(m) => labweek::scenario(&m, p, seed),
        None => p.validate().and_then(|()| labweek::check_layout(p)).map(|()| (graph::Graph::build(p), demand::generate(p, seed))),
    }
}

/// The first `n` experiments' dependency graphs, as the page draws them:
/// `{"dags": [{"samples", "rounds", "steps": [{"class", "samples", "deps"}]}]}`.
/// `class` is capacity x duration ("Multi/Long"), never a kind. Every experiment carries its
/// plan since rebuild slice 4, so every step names its class: the drawn walk, whose chain was
/// written here with `class: null` and `declared: false`, is gone.
#[wasm_bindgen]
pub fn sample_dags(params_json: &str, lab_json: &str, seed: u64, n: u32) -> String {
    answer(params(params_json).and_then(|mut p| {
        let events = week(&mut p, lab_json, seed)?;
        let dags: Vec<_> = events.iter().take(n as usize).map(dag_json).collect();
        Ok(serde_json::json!({ "dags": dags }))
    }))
}

/// `trash`: the plates the plan discards after their last step (never measured or returned).
fn dag_json(e: &DemandEvent) -> serde_json::Value {
    let steps: Vec<_> = e.dag.iter().flat_map(|d| d.steps.iter().map(declared_step)).collect();
    let trash = e.dag.as_ref().map(|d| d.trash.clone()).unwrap_or_default();
    serde_json::json!({ "samples": e.samples, "rounds": e.steps, "steps": steps, "trash": trash })
}

/// `minutes`: the step's figure in the plan, drawn at arrival (0 = the instrument's own time).
fn declared_step(s: &DagStep) -> serde_json::Value {
    serde_json::json!({ "class": protocol::class_label(s.kind), "samples": s.samples, "deps": s.deps, "minutes": s.duration })
}

/// Run a submitted experiment file — on the declared lab when one is given. Same output as
/// `simulate`; a file the engine refuses answers `{"error": "..."}` with the reason.
#[wasm_bindgen]
pub fn simulate_experiments(params_json: &str, experiments_json: &str, lab_json: &str, seed: u64) -> String {
    params(params_json)
        .and_then(|p| run_file(p, experiments_json, lab_json, seed))
        .unwrap_or_else(|why| error(&why))
}

fn run_file(mut p: parameters::Parameters, text: &str, lab_json: &str, seed: u64) -> Result<String, String> {
    let (g, events) = protocol::scenario(&mut p, text, lab(lab_json)?.as_ref(), seed)?;
    let sched = scheduler::try_from_name(&p.scheduler_type)?;
    Ok(serialize(&g, &engine::run(&g, &p, &events, seed, &*sched)))
}

/// Check a file exactly as a run would, and say what it holds (`protocol::Described`).
#[wasm_bindgen]
pub fn describe_experiments(params_json: &str, experiments_json: &str, lab_json: &str, seed: u64) -> String {
    answer(params(params_json).and_then(|mut p| {
        let m = lab(lab_json)?;
        let (_, events) = protocol::scenario(&mut p, experiments_json, m.as_ref(), seed)?;
        Ok(serde_json::json!(protocol::describe(&events)))
    }))
}

/// The week a run would generate, as an experiment file: `{"text", "experiments",
/// "caveats"}`. `text` runs under `--experiments` (and the page's own import) as the week it
/// came from; `caveats` says, a sentence each, what the file format cannot carry.
#[wasm_bindgen]
pub fn week_file(params_json: &str, lab_json: &str, seed: u64) -> String {
    answer(params(params_json).and_then(|mut p| {
        let (g, events) = facility_week(&mut p, lab_json, seed)?;
        let text = export::to_text(&export::week(&events, (&g, &p), seed)?);
        Ok(serde_json::json!({ "text": text, "experiments": events.len(), "caveats": export::caveats(&events, (&g, &p)) }))
    }))
}
