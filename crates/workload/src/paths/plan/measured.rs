//! A generated experiment's measurement on a lab that names its measuring types (#122).
//!
//! A generated plan measures at Single/Long, untyped ([`super::draw`]: a plan is a function of the
//! parameters and the seed only, never of the lab), so any Single/Long instrument could measure,
//! an incubator included, and a reader of another class never could. A lab that states
//! `measure = ["Plate reader", ...]` in its `[lab]` table names the types that perform the
//! measurement. Each generated measurement takes ONE instrument of those types
//! (`Graph::measuring`), drawn uniformly over the instruments, so each type measures in
//! proportion to its instruments. The step takes that instrument's type and its CLASS, whatever
//! the class (a Single/Short plate reader, a Multi/Long stacker reader): its plates are released
//! as that class serves them (one entry for a multi-plate instrument, one per plate for a
//! single-plate one), and its drawn minutes are restated in that class's bin, so the plan scales
//! them by the type's own mean as it does any drawn step's (`plan::figure`).
//!
//! [`for_run`] is the ONE place a measurement is named (#130): the engine calls it for each
//! experiment when a run starts (`engine::core::Setup::new`), and [`name_week`] calls it for a
//! whole week where anything reads a week before it runs (sizing, the page's preview, a saved
//! file), so each of them names the instrument type and class the run will measure at.
//!
//! The draw has its own stream, seeded by (run seed, experiment) and [`MEASURE_SEED_SALT`], so it
//! moves no draw of any other stream, and a lab that names no measuring type draws nothing and
//! runs exactly as before. A file's experiment names what it means (`measure_type`) and is left
//! alone, and so is a measurement already named, so naming a named week again changes nothing.

use crate::demand::DemandEvent;
use crate::graph::{Graph, MEASUREMENT_TRAITS};
use crate::parameters::Parameters;
use crate::paths::dag::ExperimentDag;
use crate::streams::experiment_seed;
use rand::{Rng, SeedableRng};
use std::sync::Arc;

/// Salt for the measurement stream, so naming the measuring instrument moves no other draw.
pub const MEASURE_SEED_SALT: u64 = 0x4D_45_41_53_55_52; // "MEASUR"

/// Experiment `experiment`'s `dag` with its measurement named as a run of `seed` on `graph` names
/// it, or `None` when nothing changes (see [`name_measurement`]).
pub fn for_run(dag: &ExperimentDag, graph: &Graph, params: &Parameters, seed: u64, experiment: usize) -> Option<ExperimentDag> {
    name_measurement(dag, graph, params, experiment_seed(seed, experiment) ^ MEASURE_SEED_SALT)
}

/// `events` with each generated measurement named as a run of `seed` on `graph` names it
/// ([`for_run`]): what sizing, the page's preview and a saved file read in place of the week.
pub fn name_week(events: &[DemandEvent], graph: &Graph, params: &Parameters, seed: u64) -> Vec<DemandEvent> {
    let named = |e: &DemandEvent| {
        let dag = e.dag.as_deref().and_then(|d| for_run(d, graph, params, seed, e.experiment_id));
        DemandEvent { dag: dag.map(Arc::new).or_else(|| e.dag.clone()), ..e.clone() }
    };
    events.iter().map(named).collect()
}

/// `dag` with its measurement on one instrument of the lab's measuring types, drawn from
/// `stream`, or `None` when nothing changes: a file's plan, a measurement already named, or a lab
/// that names no measuring type.
pub fn name_measurement(dag: &ExperimentDag, graph: &Graph, params: &Parameters, stream: u64) -> Option<ExperimentDag> {
    if !dag.drawn || dag.steps.len() < 3 || dag.measurement_type().is_some() || graph.measure_types().is_empty() {
        return None;
    }
    let pool = graph.measuring();
    if pool.is_empty() {
        return None;
    }
    let node = pool[rand::rngs::StdRng::seed_from_u64(stream).gen_range(0..pool.len())];
    let mut out = dag.clone();
    let m = out.steps.len() - 2;
    let step = &mut out.steps[m];
    let bin = MEASUREMENT_TRAITS.processing_time(params);
    if bin > 0.0 {
        step.duration *= node.traits.processing_time(params) / bin;
    }
    step.kind = node.traits;
    step.instrument_type = node.instrument_type.clone();
    Some(out)
}

#[cfg(test)]
#[path = "measuredtests.rs"]
mod tests;
