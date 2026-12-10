//! A generated experiment's FULL plan, drawn at arrival (rebuild slice 4, Q4; ENGINE_PLAN 3.2).
//!
//! Moved here from `dag.rs` (`assign_dags`, `draw`, `processing_round`, `partition` and their
//! tests), which drew a DAG only when the samples or steps range was widened and otherwise left
//! the walk to pick each plate's class as the plate reached a round. Now EVERY generated event
//! gets one, and everything the walk used to draw on its own rng is drawn here instead, from
//! the plan's own salted stream: each processing step's class and minutes, the measurement's
//! minutes, which plates are measured, which are discarded, and every plate's storage minutes.
//! The walk then draws only failures, plus, on a declared lab, each instrument's own time at the
//! visit (`Graph::served_on`, scaled by the plan's figure), so no rule's routing can change what an
//! experiment needs.
//!
//! **The class mix is `Parameters::class_mix`** over Single/Long, Multi/Short and Multi/Long, and
//! nothing else: a plan is a function of the parameters and the seed ONLY, so changing the lab
//! never changes the work (slice 1; it used to be weighted by the facility's instrument counts,
//! the weighting the drawn walk applied per plate). The old `dag::draw` picked uniformly from
//! all four `DEFAULT_PROCESSING_TYPES`, storage included.
//! `tests/it/demand/classmix.rs` pins it.

use super::super::dag::{DagStep, ExperimentDag, SampleId, StepId, close_out, stage};
use crate::demand::DemandEvent;
use crate::graph::{DEFAULT_PROCESSING_TYPES, MEASUREMENT_TRAITS, NodeTraits, STORAGE_TRAITS};
use crate::parameters::Parameters;
use rand::{Rng, SeedableRng};
use std::sync::Arc;

/// Salt for the plan rng, so drawing a plan never perturbs the arrival, complexity, priority,
/// deadline, ticket, service or weight streams. Replaces `DAG_SEED_SALT`, whose stream drew
/// shape only.
pub const PLAN_SEED_SALT: u64 = 0x50_4C_41_4E_53_00; // "PLANS"

/// Chance a round runs CONCURRENTLY with the previous one (same predecessors)
/// rather than after it. The only source of depth variety at fixed `steps`, and
/// therefore the only reason declared depth is not another name for `steps + 3`.
const CONCURRENT_ROUND_PROB: f64 = 0.35;

/// Chance a round keeps its samples together on one node instead of splitting
/// them across parallel nodes.
const CONVERGE_PROB: f64 = 0.5;

/// Widest sample fan-out a single round may declare.
const MAX_FANOUT: usize = 4;

/// A plan for every event, from one salted stream, classes weighted by `params.class_mix`.
pub fn assign_plans(events: &mut [DemandEvent], params: &Parameters, seed: u64) {
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed ^ PLAN_SEED_SALT);
    for e in events.iter_mut() {
        e.dag = Some(Arc::new(draw(e.samples, e.steps, params, &mut rng)));
    }
}

/// retrieve -> `rounds` processing rounds -> measurement -> return to storage, with every
/// figure drawn: the steps and their classes and minutes, then [`ends`].
pub fn draw(samples: usize, rounds: usize, params: &Parameters, rng: &mut impl Rng) -> ExperimentDag {
    let all: Vec<SampleId> = (0..samples.max(1) as SampleId).collect();
    let mut steps = vec![stage(STORAGE_TRAITS, all.clone(), Vec::new(), params, false)];
    let (mut frontier, mut prior) = (vec![0usize], vec![0usize]);
    for _ in 0..rounds.max(1) {
        let concurrent = steps.len() > 1 && rng.gen_bool(CONCURRENT_ROUND_PROB);
        let deps = if concurrent { prior.clone() } else { frontier.clone() };
        let made = processing_round(&mut steps, deps.clone(), &all, params, rng);
        if concurrent {
            frontier.extend(&made);
        } else {
            (prior, frontier) = (deps, made);
        }
    }
    let mut dag = close_out(steps, all, frontier, params, samples);
    ends(&mut dag, params, rng);
    dag
}

/// One round: draw a class and its minutes, partition the samples across it, emit a step per
/// part. Every part shares `deps` (and the minutes), so divergence is visible in `deps` alone.
fn processing_round(
    steps: &mut Vec<DagStep>,
    deps: Vec<StepId>,
    pool: &[SampleId],
    params: &Parameters,
    rng: &mut impl Rng,
) -> Vec<StepId> {
    let kind = weighted(&params.class_mix, rng);
    let minutes = kind.sample_processing_time(params, rng);
    let first = steps.len();
    for part in partition(pool, rng) {
        steps.push(DagStep { duration: minutes, ..stage(kind, part, deps.clone(), params, false) });
    }
    (first..steps.len()).collect()
}

/// The classes `class_mix` weights, in its order: Single/Long, Multi/Short, Multi/Long.
fn mix_classes() -> [NodeTraits; 3] {
    [MEASUREMENT_TRAITS, DEFAULT_PROCESSING_TYPES[0], DEFAULT_PROCESSING_TYPES[1]]
}

/// A class with probability proportional to its `class_mix` weight, from ONE f64 of the rng
/// (`validate` refuses a non-finite, negative or all-zero mix). The last class with weight
/// absorbs rounding at the top of the range.
fn weighted(mix: &[f64; 3], rng: &mut impl Rng) -> NodeTraits {
    let total: f64 = mix.iter().sum();
    let mut r = rng.r#gen::<f64>() * total;
    let classes = mix_classes();
    let mut last = classes[0];
    for (&class, &w) in classes.iter().zip(mix) {
        if w <= 0.0 {
            continue;
        }
        last = class;
        if r < w {
            return class;
        }
        r -= w;
    }
    last
}

/// Either all samples together (convergence) or dealt round-robin into `k`
/// parallel groups (divergence). One sample can only converge.
fn partition(all: &[SampleId], rng: &mut impl Rng) -> Vec<Vec<SampleId>> {
    if all.len() < 2 || rng.gen_bool(CONVERGE_PROB) {
        return vec![all.to_vec()];
    }
    let k = rng.gen_range(2..=all.len().min(MAX_FANOUT) as u64) as usize;
    let mut parts = vec![Vec::new(); k];
    for (i, &s) in all.iter().enumerate() {
        parts[i % k].push(s);
    }
    parts
}

/// Everything around the steps that the walk used to draw for itself: the measurement's
/// minutes, the discarded plates (each with `trash_probability`), the measured plates (one plate alone, else each with probability 1/2 and
/// at least one, never a discarded one), and every plate's retrieve and return minutes.
fn ends(dag: &mut ExperimentDag, params: &Parameters, rng: &mut impl Rng) {
    let n = dag.samples as usize;
    let m = dag.steps.len() - 2;
    dag.steps[m].duration = MEASUREMENT_TRAITS.sample_processing_time(params, rng);
    dag.trash = plates(n).filter(|_| rng.r#gen::<f64>() < params.trash_probability).collect();
    let chosen = measured(n, rng);
    dag.measure = Some(chosen.into_iter().filter(|p| !dag.trash.contains(p)).collect());
    dag.retrieve = Some(plates(n).map(|_| STORAGE_TRAITS.sample_processing_time(params, rng)).collect());
    dag.returns = Some(plates(n).map(|_| STORAGE_TRAITS.sample_processing_time(params, rng)).collect());
    dag.drawn = true;
}

fn plates(n: usize) -> std::ops::Range<SampleId> {
    0..n as SampleId
}

/// The measured subset the walk used to draw (`select_dots_to_measure`, deleted).
fn measured(n: usize, rng: &mut impl Rng) -> Vec<SampleId> {
    if n == 1 {
        return vec![0];
    }
    let mut chosen: Vec<SampleId> = plates(n).filter(|_| rng.r#gen_bool(0.5)).collect();
    if chosen.is_empty() {
        chosen.push(rng.r#gen_range(0..n as u64) as SampleId);
    }
    chosen
}

#[cfg(test)]
#[path = "drawtests.rs"]
mod tests;
