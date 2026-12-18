//! `paths::work` and `Plan::from_dag`: every expected number is worked by hand from the plan,
//! never recorded from a run.

use crate::graph::{Graph, MEASUREMENT_TRAITS, NodeCapacity, NodeDuration, NodeTraits};
use crate::parameters::Parameters;
use crate::paths::plan::{Plan, PlanStep, PlatePlan};
use crate::paths::work::{Progress, ends_remaining, mean_hop, path_remaining, step_remaining, upward_ranks, work_remaining, work_total};

const MULTI_SHORT: NodeTraits = NodeTraits::new(NodeCapacity::MultiSample, NodeDuration::ShortDuration);
const SINGLE_LONG: NodeTraits = NodeTraits::new(NodeCapacity::SingleSample, NodeDuration::LongDuration);

fn step(class: NodeTraits, plates: &[u16], deps: &[u16], minutes: f64) -> PlanStep {
    PlanStep { class, plates: plates.to_vec(), deps: deps.to_vec(), minutes, declared: true, own_time: false, max_wait: None, spread: None, instrument_type: None, window: Default::default() }
}

fn ends(n: usize, retrieve_min: f64, return_min: f64) -> Vec<PlatePlan> {
    (0..n).map(|_| PlatePlan { retrieve_min, return_min, measured: true, trash_after: None, own_retrieve: false, own_return: false }).collect()
}

/// Two plates (retrieve 3, return 1): a 5-min Multi batch, a 10-min Single incubation of both
/// plates, then a 4-min measurement of plate 1.
fn two_plates() -> Plan {
    let steps = vec![step(MULTI_SHORT, &[0, 1], &[], 5.0), step(SINGLE_LONG, &[0, 1], &[0], 10.0), step(MEASUREMENT_TRAITS, &[1], &[1], 4.0)];
    Plan { steps, plates: ends(2, 3.0, 1.0) }
}

/// Hop 0.5 between different classes, 0 within one (measure shares incubate's class).
fn hop(a: NodeTraits, b: NodeTraits) -> f64 {
    if a == b { 0.0 } else { 0.5 }
}

/// 5 x 1 (one batch) + 10 x 2 (one service per plate) + 4 x 1 + 2 x (3 + 1) = 37.
#[test]
fn a_single_step_counts_per_plate_and_a_multi_batch_once() {
    assert_eq!(work_total(&two_plates()), 37.0);
}

/// Remaining work drops by PLANNED minutes: 37, then 32 (the batch), 22 (one incubation), 19
/// (plate 0 retrieved), and 0 once everything is done.
#[test]
fn remaining_work_drops_by_each_completed_stage() {
    let plan = two_plates();
    let mut p = Progress::new(&plan);
    assert_eq!(work_remaining(&plan, &p), 37.0);
    p.complete(&plan, 0, 1);
    assert_eq!(work_remaining(&plan, &p), 32.0, "a Multi step completes as one batch");
    p.complete(&plan, 1, 1);
    assert_eq!(work_remaining(&plan, &p), 22.0);
    p.retrieved[0] = true;
    assert_eq!(work_remaining(&plan, &p), 19.0);
    p.complete(&plan, 1, 9);
    p.complete(&plan, 2, 1);
    p.retrieved[1] = true;
    p.returned = vec![true, true];
    assert_eq!(work_remaining(&plan, &p), 0.0);
}

/// The split by step: 5 (the batch), 20 (two incubations), 4 (the measurement) and 8 at storage
/// add up to the 37 left; one incubation done leaves 10 on that step, and the batch none.
#[test]
fn remaining_work_splits_by_step_and_storage() {
    let plan = two_plates();
    let mut p = Progress::new(&plan);
    let split = |p: &Progress| [step_remaining(&plan, p, 0), step_remaining(&plan, p, 1), step_remaining(&plan, p, 2), ends_remaining(&plan, p)];
    assert_eq!(split(&p), [5.0, 20.0, 4.0, 8.0]);
    p.complete(&plan, 0, 1);
    p.complete(&plan, 1, 1);
    p.retrieved[0] = true;
    assert_eq!(split(&p), [0.0, 10.0, 4.0, 5.0]);
    assert_eq!(split(&p).iter().sum::<f64>(), work_remaining(&plan, &p));
}

/// retrieve 3, hop 0.5, batch 5 (8.5), hop 0.5, incubate 10 (19), measure 4 on the same class
/// (23), hop 0.5 home, return 1: 24.5. Once the batch and both incubations are done, only
/// the measurement and the return are left: no hop into it (same class) + 4 + 0.5 + 1 = 5.5.
#[test]
fn the_remaining_path_is_the_longest_chain_with_its_hops() {
    let plan = two_plates();
    let mut p = Progress::new(&plan);
    assert_eq!(path_remaining(&plan, &p, &hop), 24.5);
    p.retrieved = vec![true, true];
    p.complete(&plan, 0, 2);
    p.complete(&plan, 1, 2);
    assert_eq!(path_remaining(&plan, &p, &hop), 4.0 + 0.5 + 1.0);
}

/// Two branches run in parallel, so the path takes the longer (30), not the sum; the work
/// counts both. Then a 5-min batch: path 35, work 45 (no ends, no hops).
#[test]
fn parallel_branches_add_to_work_but_not_to_the_path() {
    let steps = vec![step(SINGLE_LONG, &[0], &[], 10.0), step(SINGLE_LONG, &[1], &[], 30.0), step(MULTI_SHORT, &[0, 1], &[0, 1], 5.0)];
    let plan = Plan { steps, plates: ends(2, 0.0, 0.0) };
    let zero = |_: NodeTraits, _: NodeTraits| 0.0;
    assert_eq!((work_total(&plan), path_remaining(&plan, &Progress::new(&plan), &zero)), (45.0, 35.0));
}

const LAB: &str = r#"
[transit]
within_bench = 0.5
between_benches = 0.5
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "single", duration = "short", processing_time = 2.0 },
  { name = "Fast",  capacity = "multi",  duration = "short", processing_time = 4.0 },
  { name = "Slow",  capacity = "multi",  duration = "short", processing_time = 6.0 },
  { name = "Inc",   capacity = "single", duration = "long",  processing_time = 10.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

const FILE: &str = r#"{"experiments":[{"samples":2,"measure":[1],"steps":[
    {"kind":"liquid","samples":[0,1],"deps":[]},
    {"kind":"incubate","samples":[0,1],"deps":[0],"duration":240.0,"max_wait":5.0}]}]}"#;

fn lab_plan() -> (Graph, Parameters, Plan) {
    let mut params = Parameters::default();
    let manifest = lab_manifest::parse(LAB).expect("a valid lab");
    let (graph, events) = crate::protocol::scenario(&mut params, FILE, Some(&manifest), 42).expect("a valid file");
    let plan = Plan::from_dag(events[0].dag.as_deref().expect("a declared DAG"), &graph, &params);
    (graph, params, plan)
}

/// The liquid step takes the class mean (4 + 6) / 2 = 5 and is not declared; the incubation
/// keeps its declared 240 and its max_wait; the measurement is plate 1 only, after it, at
/// the Single/Long mean 10. Each plate: retrieve = 2 staging + 2 at the Store, return 2.
#[test]
fn a_declared_dag_becomes_its_plan() {
    let (_, _, plan) = lab_plan();
    let s = &plan.steps;
    assert_eq!(s.len(), 3);
    assert_eq!((s[0].minutes, s[0].declared, s[0].deps.clone()), (5.0, false, vec![]));
    assert_eq!((s[1].minutes, s[1].declared, s[1].max_wait, s[1].deps.clone()), (240.0, true, Some(5.0), vec![0]));
    assert_eq!((s[2].class, s[2].plates.clone(), s[2].deps.clone(), s[2].minutes), (MEASUREMENT_TRAITS, vec![1], vec![1], 10.0));
    let p = &plan.plates;
    assert_eq!((p[0].retrieve_min, p[0].return_min, p[0].measured, p[1].measured), (4.0, 2.0, false, true));
}

/// An undeclared step runs at each instrument's own mean (5 x 4/5 and 5 x 6/5); a declared one
/// is literal anywhere.
#[test]
fn minutes_on_an_instrument_rescale_only_an_undeclared_step() {
    let (graph, params, plan) = lab_plan();
    let id = |name: &str| graph.nodes.iter().position(|n| n.name.as_deref() == Some(name)).expect("named");
    assert_eq!(plan.minutes_on(0, id("Fast"), &graph, &params), 4.0);
    assert_eq!(plan.minutes_on(0, id("Slow"), &graph, &params), 6.0);
    assert_eq!(plan.minutes_on(1, id("Inc"), &graph, &params), 240.0);
}

/// One bench at 0.5 everywhere: every pair of distinct instruments is 0.5 apart.
#[test]
fn the_mean_hop_averages_over_pairs_of_instruments() {
    let (graph, _, _) = lab_plan();
    assert_eq!(mean_hop(&graph, MULTI_SHORT, SINGLE_LONG), 0.5);
    assert_eq!(mean_hop(&graph, MULTI_SHORT, MULTI_SHORT), 0.5, "Fast to Slow, never a node to itself");
}

/// A plate the plan discards is trashed, never returned: its return minutes are no work, so
/// sjf/ljf/hrrn do not rank a job as longer for a return that is never served (rebuild slice 7b).
/// Plate 1 of `two_plates` discarded: 37 - 1 = 36, and completing its disposal leaves the
/// remaining work untouched by that return.
#[test]
fn a_discarded_plates_return_is_not_work() {
    let mut plan = two_plates();
    plan.plates[1].trash_after = Some(2);
    assert_eq!(work_total(&plan), 36.0);
    let mut p = Progress::new(&plan);
    p.returned[1] = true;
    assert_eq!(work_remaining(&plan, &p), 36.0, "a disposal marks the plate returned and drops nothing");
}

/// HEFT's upward rank, by hand with hop 0.5 between classes. `two_plates`: the measurement (4 min)
/// ends the plan with the hop into storage and plate 1's 1-min return, 4 + 0.5 + 1 = 5.5; the
/// incubation adds its 10 and no hop (same class as the measurement): 15.5; the batch adds its 5
/// and a 0.5 hop: 21.
#[test]
fn the_upward_rank_is_minutes_plus_the_longest_way_on() {
    assert_eq!(upward_ranks(&two_plates(), &hop), [21.0, 15.5, 5.5]);
}

/// The MAX over successors, not the sum: a root followed by a 20-min and a 3-min branch ranks
/// on the 20-min one. Both leaves end the plan (plate 0's return is 1 min): leaves 20.5 + 1 and
/// 3.5 + 1; the root is 2 + 0.5 + 21.5 = 24, a rank no sum of the branches would give.
#[test]
fn the_upward_rank_follows_the_longest_branch() {
    let steps = vec![step(MULTI_SHORT, &[0], &[], 2.0), step(SINGLE_LONG, &[0], &[0], 20.0), step(MEASUREMENT_TRAITS, &[0], &[0], 3.0)];
    let plan = Plan { steps, plates: ends(1, 3.0, 1.0) };
    let ranks = upward_ranks(&plan, &hop);
    assert_eq!(ranks[0], 2.0 + 0.5 + 20.0 + 0.5 + 1.0);
    assert!(ranks[1] > ranks[2]);
}

/// A plan whose every plate is discarded returns nothing, so its last step ends the rank with no
/// hop into storage.
#[test]
fn a_discarded_plate_adds_no_return_to_the_rank() {
    let mut plan = two_plates();
    plan.plates.iter_mut().for_each(|p| p.trash_after = Some(2));
    assert_eq!(upward_ranks(&plan, &hop)[2], 4.0);
}
