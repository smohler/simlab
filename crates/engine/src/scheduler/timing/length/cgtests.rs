//! Coffman-Graham's labelling taken literally (Coffman and Graham 1972), as the ORACLE the
//! futures order (`futures.rs`) must agree with: phase 1 run over the whole union of DAGs at
//! once, with a heap, against the order `Futures` keeps one future at a time.

use super::futures::Futures;
use crate::engine::core::ExpId;
use crate::graph::{NodeCapacity, NodeDuration, NodeTraits};
use crate::paths::plan::{Plan, PlanStep};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};
use std::sync::Arc;

/// An experiment in the system: its id, when it was submitted, and its plan.
type Arrival = (ExpId, f64, Arc<Plan>);

/// The Coffman-Graham labels (1 for the first labelled) of the union of `plans`' step DAGs, one
/// vector per experiment, indexed by step: phase 1 as the paper states it, over the whole union at
/// once, except that tasks with the same successor sequence take ONE label (the paper hands them
/// distinct labels in an arbitrary order; the engine breaks that tie FIFO instead).
fn label(plans: &[Arrival]) -> BTreeMap<ExpId, Vec<u32>> {
    let tasks = Tasks::new(plans);
    let mut labels = vec![0u32; tasks.count];
    let mut waiting: Vec<usize> = tasks.after.iter().map(Vec::len).collect();
    let mut ready: BinaryHeap<Reverse<(Vec<u32>, usize)>> = (0..tasks.count).filter(|&t| waiting[t] == 0).map(|t| Reverse((Vec::new(), t))).collect();
    let mut next = 1;
    while let Some(Reverse((seq, t))) = ready.pop() {
        let mut batch = vec![t];
        while ready.peek().is_some_and(|Reverse((s, _))| *s == seq) {
            batch.push(ready.pop().expect("peeked").0 .1);
        }
        batch.iter().for_each(|&t| labels[t] = next);
        next += 1;
        for p in batch.iter().flat_map(|&t| tasks.before[t].iter().copied()) {
            waiting[p] -= 1;
            if waiting[p] == 0 {
                ready.push(Reverse((decreasing(&tasks.after[p], &labels), p)));
            }
        }
    }
    tasks.split(plans, &labels)
}

/// The labels of `tasks`, largest first.
fn decreasing(tasks: &[usize], labels: &[u32]) -> Vec<u32> {
    let mut seq: Vec<u32> = tasks.iter().map(|&t| labels[t]).collect();
    seq.sort_unstable_by(|a, b| b.cmp(a));
    seq
}

/// The union DAG: every step of every plan is one task; `after[t]` are the tasks that wait for
/// `t` and `before[t]` the tasks `t` waits for.
struct Tasks {
    count: usize,
    after: Vec<Vec<usize>>,
    before: Vec<Vec<usize>>,
}

impl Tasks {
    fn new(plans: &[Arrival]) -> Self {
        let count = plans.iter().map(|(_, _, p)| p.steps.len()).sum();
        let (mut after, mut before) = (vec![Vec::new(); count], vec![Vec::new(); count]);
        let mut base = 0;
        for (_, _, plan) in plans {
            for (i, s) in plan.steps.iter().enumerate() {
                for &d in &s.deps {
                    after[base + usize::from(d)].push(base + i);
                    before[base + i].push(base + usize::from(d));
                }
            }
            base += plan.steps.len();
        }
        Self { count, after, before }
    }

    /// Each experiment's slice of the flat labels.
    fn split(&self, plans: &[Arrival], labels: &[u32]) -> BTreeMap<ExpId, Vec<u32>> {
        let mut base = 0;
        let mut out = BTreeMap::new();
        for (id, _, plan) in plans {
            out.insert(*id, labels[base..base + plan.steps.len()].to_vec());
            base += plan.steps.len();
        }
        out
    }
}

const CLASS: NodeTraits = NodeTraits::new(NodeCapacity::MultiSample, NodeDuration::ShortDuration);

/// A plan of unit steps with these `deps`.
fn dag(deps: &[&[u16]]) -> Arc<Plan> {
    let step = |d: &&[u16]| PlanStep { class: CLASS, plates: vec![0], deps: d.to_vec(), minutes: 1.0, declared: true, own_time: false, max_wait: None, spread: None, instrument_type: None, window: Default::default() };
    Arc::new(Plan { steps: deps.iter().map(step).collect(), plates: Vec::new() })
}

/// The whole union labelled, in arrival order.
fn labelled(plans: &[&[&[u16]]]) -> Vec<Vec<u32>> {
    let all: Vec<Arrival> = plans.iter().enumerate().map(|(i, p)| (i, i as f64, dag(p))).collect();
    label(&all).into_values().collect()
}

/// Coffman and Graham's rule, by hand: s2 and s3 are sinks with the same (empty) future, so
/// they share label 1. s0 precedes both, so its successor sequence is (1, 1); s1 precedes s3
/// alone, (1). Both are two levels deep, but (1) is lexicographically smaller than (1, 1), so s1
/// is labelled first (2) and s0 last (3). A depth rule would tie them.
#[test]
fn the_task_with_the_lexicographically_smaller_successors_is_labelled_first() {
    assert_eq!(labelled(&[&[&[], &[], &[0], &[0, 1]]]), [[3, 2, 1, 1]]);
}

/// Labels are over the UNION of the experiments in the system: a 3-chain next to a lone step.
/// The sinks (the chain's tail and the lone step) go first and share label 1; the chain then
/// climbs 2 and 3 (the head).
#[test]
fn labels_run_over_every_experiment_in_the_system_at_once() {
    assert_eq!(labelled(&[&[&[], &[0], &[1]], &[&[]]]), [vec![3, 2, 1], vec![1]]);
}

/// Shapes that differ in depth, width and joins, arriving in this order.
const SHAPES: &[&[&[u16]]] = &[
    &[&[], &[0], &[1]],
    &[&[]],
    &[&[], &[], &[0], &[0, 1]],
    &[&[], &[0], &[0], &[1, 2]],
    &[&[], &[0], &[1], &[2], &[3]],
    &[&[], &[], &[0, 1]],
    &[&[], &[0], &[0]],
];

/// The order `Futures` keeps IS the union labelling, for every task and every pair: no matter
/// which shapes are in the system or in what order they arrived (futures are interned as the
/// shapes come, so a late one lands BETWEEN earlier ones), two tasks compare, tie and differ as
/// their labels do.
#[test]
fn the_futures_order_is_the_order_of_the_union_labelling() {
    for order in [[0, 1, 2, 3, 4, 5, 6], [6, 5, 4, 3, 2, 1, 0], [3, 0, 6, 2, 5, 1, 4]] {
        let all: Vec<Arrival> = order.iter().enumerate().map(|(i, &s)| (i, i as f64, dag(SHAPES[s]))).collect();
        let labels = label(&all);
        let mut futures = Futures::default();
        let types: Vec<Vec<u32>> = all.iter().map(|(_, _, p)| futures.futures_of(p)).collect();
        let tasks: Vec<(u32, u32)> = all.iter().zip(&types).flat_map(|((id, ..), t)| t.iter().enumerate().map(|(s, &f)| (labels[id][s], f))).collect();
        for &(la, fa) in &tasks {
            for &(lb, fb) in &tasks {
                assert_eq!(la.cmp(&lb), futures.rank(fa).cmp(&futures.rank(fb)), "order {order:?}: labels {la} {lb}");
            }
        }
    }
}
