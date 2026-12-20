//! A generated experiment's measurement on a lab that names its measuring types (#122).
//!
//! A generated plan measures at Single/Long, untyped ([`super::draw`]: a plan is a function of the
//! parameters and the seed only, never of the lab), so any Single/Long instrument could measure,
//! an incubator included, and a reader of another class never could. A lab that states
//! `measure = ["Plate reader", ...]` in its `[lab]` table names the types that perform the
//! measurement. When a run starts (`engine::core::Setup::new`) each generated measurement takes ONE
//! instrument of those types (`Graph::measuring`), drawn uniformly over the instruments, so each
//! type measures in proportion to its instruments. The step takes that instrument's type and its
//! CLASS, whatever the class (a Single/Short plate reader, a Multi/Long stacker reader): its plates
//! are released as that class serves them (one entry for a multi-plate instrument, one per plate
//! for a single-plate one), and its drawn minutes are restated in that class's bin, so the plan
//! scales them by the type's own mean as it does any drawn step's (`plan::figure`).
//!
//! The draw has its own stream, seeded by (run seed, experiment) and [`MEASURE_SEED_SALT`], so it
//! moves no draw of any other stream, and a lab that names no measuring type draws nothing and
//! runs exactly as before. A file's experiment names what it means (`measure_type`) and is left
//! alone.

use crate::graph::{Graph, MEASUREMENT_TRAITS};
use crate::parameters::Parameters;
use crate::paths::dag::ExperimentDag;
use rand::{Rng, SeedableRng};

/// Salt for the measurement stream, so naming the measuring instrument moves no other draw.
pub const MEASURE_SEED_SALT: u64 = 0x4D_45_41_53_55_52; // "MEASUR"

/// `dag` with its measurement on one instrument of the lab's measuring types, drawn from
/// `stream`, or `None` when nothing changes: a file's plan, or a lab that names no measuring type.
pub fn name_measurement(dag: &ExperimentDag, graph: &Graph, params: &Parameters, stream: u64) -> Option<ExperimentDag> {
    if !dag.drawn || dag.steps.len() < 3 || graph.measure_types().is_empty() {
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
