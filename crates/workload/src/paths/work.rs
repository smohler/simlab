//! An experiment's WORK, measured on its [`Plan`] (rebuild slice 3; ENGINE_PLAN section 3.1,
//! Q5). Two quantities, because the rules ask two different questions:
//!
//! - [`work_total`] / [`work_remaining`]: SERVER DEMAND in instrument-minutes, what sjf, ljf,
//!   hrrn, srtf and lrtf are defined on. Every step that holds an instrument counts: each
//!   processing step, the measurement (it competes in the same Single/Long pool), and each
//!   plate's retrieve and return. A Single step counts once per plate (each plate is served on
//!   its own); a Multi step counts once (the batch is one service). Transit and waiting hold no
//!   instrument and are excluded, and so are parks: they depend on the schedule, not the plan.
//! - [`path_remaining`]: a TIME-TO-FINISH lower bound, the longest chain of remaining stages
//!   with the mean hop between consecutive classes, what llf's laxity and heft's rank need.
//!
//! A discarded plate's return is not work: it is trashed, never returned.
//!
//! Remaining work drops by a stage's PLANNED minutes when it completes ([`Progress`]), so it is a
//! property of the plan and never goes negative on a slow instrument; the minutes actually served
//! are the engine's to record. Nothing reads these yet: the rebuilt engine (slice 5) maintains a
//! `Progress` per experiment and the rules that rank on work read it from there.

use super::plan::Plan;
use crate::graph::{Graph, NodeCapacity, NodeTraits, STORAGE_TRAITS};

/// What of a plan is done: plates completed per step (a Multi step's whole group at once), and
/// which plates have been retrieved and returned.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub done: Vec<u16>,
    pub retrieved: Vec<bool>,
    pub returned: Vec<bool>,
}

impl Progress {
    /// Nothing done.
    pub fn new(plan: &Plan) -> Self {
        Self { done: vec![0; plan.steps.len()], retrieved: vec![false; plan.plates.len()], returned: vec![false; plan.plates.len()] }
    }

    /// Step `step` served `plates` more plates. A Multi step is one batch, so any completion
    /// of it completes its whole group.
    pub fn complete(&mut self, plan: &Plan, step: usize, plates: u16) {
        let s = &plan.steps[step];
        let all = s.plates.len() as u16;
        let served = if s.class.capacity == NodeCapacity::MultiSample { all } else { plates };
        self.done[step] = (self.done[step] + served).min(all);
    }

    fn step_done(&self, plan: &Plan, step: usize) -> bool {
        self.done[step] as usize >= plan.steps[step].plates.len()
    }
}

/// How many services a step is: one per plate on a Single instrument, one batch on a Multi one.
fn services(class: NodeTraits, plates: usize) -> usize {
    if class.capacity == NodeCapacity::MultiSample { 1 } else { plates }
}

/// Server demand of the whole plan, in instrument-minutes.
pub fn work_total(plan: &Plan) -> f64 {
    let steps: f64 = plan.steps.iter().map(|s| s.minutes * services(s.class, s.plates.len()) as f64).sum();
    steps + plan.plates.iter().map(|p| p.retrieve_min + returning(p)).sum::<f64>()
}

/// A plate's return minutes: none for a plate its plan discards, which is trashed and never
/// returned to storage, so it holds no storage instrument for a return.
fn returning(p: &super::plan::PlatePlan) -> f64 {
    if p.trash_after.is_some() { 0.0 } else { p.return_min }
}

/// Server demand not yet served: [`work_total`] less the planned minutes of what is done.
pub fn work_remaining(plan: &Plan, progress: &Progress) -> f64 {
    let served_steps: f64 = plan.steps.iter().zip(&progress.done).map(|(s, &d)| done_minutes(s.class, s.minutes, d, s.plates.len())).sum();
    let ends = plan.plates.iter().zip(progress.retrieved.iter().zip(&progress.returned));
    let served_ends: f64 = ends.map(|(p, (&r, &t))| if r { p.retrieve_min } else { 0.0 } + if t { returning(p) } else { 0.0 }).sum();
    (work_total(plan) - served_steps - served_ends).max(0.0)
}

/// Server demand of step `i` not yet served: its planned minutes per service still to come. The
/// steps' figures and [`ends_remaining`] add up to [`work_remaining`], split by where the work is.
pub fn step_remaining(plan: &Plan, progress: &Progress, i: usize) -> f64 {
    let s = &plan.steps[i];
    s.minutes * services(s.class, s.plates.len()) as f64 - done_minutes(s.class, s.minutes, progress.done[i], s.plates.len())
}

/// Storage demand not yet served: the retrievals and returns still to come.
pub fn ends_remaining(plan: &Plan, progress: &Progress) -> f64 {
    let ends = plan.plates.iter().zip(progress.retrieved.iter().zip(&progress.returned));
    ends.map(|(p, (&r, &t))| if r { 0.0 } else { p.retrieve_min } + if t { 0.0 } else { returning(p) }).sum()
}

fn done_minutes(class: NodeTraits, minutes: f64, done: u16, plates: usize) -> f64 {
    let multi = class.capacity == NodeCapacity::MultiSample;
    if multi { if done as usize >= plates { minutes } else { 0.0 } } else { minutes * done as f64 }
}

/// The longest chain still ahead, in minutes: the unfinished retrieval, every unfinished step
/// on the longest dependency chain with `hop(from, to)` charged on each edge INTO an unfinished
/// stage, and the return. Finished stages cost nothing and neither does the edge into one.
pub fn path_remaining(plan: &Plan, progress: &Progress, hop: &dyn Fn(NodeTraits, NodeTraits) -> f64) -> f64 {
    let start = longest(plan.plates.iter().zip(&progress.retrieved).filter(|(_, r)| !**r).map(|(p, _)| p.retrieve_min));
    let mut ends = vec![0.0; plan.steps.len()];
    for i in 0..plan.steps.len() {
        ends[i] = step_end(plan, progress, i, start, &ends, hop);
    }
    let back = longest(plan.plates.iter().zip(&progress.returned).filter(|(_, t)| !**t).map(|(p, _)| p.return_min));
    let mut parent = vec![false; plan.steps.len()];
    plan.steps.iter().flat_map(|s| &s.deps).for_each(|&d| parent[d as usize] = true);
    let leaves = (0..plan.steps.len()).filter(|&i| !parent[i]);
    let home = |i: usize| ends[i] + if back > 0.0 { hop(plan.steps[i].class, STORAGE_TRAITS) } else { 0.0 };
    longest(leaves.map(home).chain(std::iter::once(start))) + back
}

/// When step `i` would end along its longest chain, from the ends of its deps (or `start`).
fn step_end(plan: &Plan, progress: &Progress, i: usize, start: f64, ends: &[f64], hop: &dyn Fn(NodeTraits, NodeTraits) -> f64) -> f64 {
    let s = &plan.steps[i];
    if progress.step_done(plan, i) {
        return longest(s.deps.iter().map(|&d| ends[d as usize]).chain(std::iter::once(0.0)));
    }
    let before = match s.deps.is_empty() {
        true => start + hop(STORAGE_TRAITS, s.class),
        false => longest(s.deps.iter().map(|&d| ends[d as usize] + hop(plan.steps[d as usize].class, s.class))),
    };
    before + s.minutes
}

fn longest(xs: impl Iterator<Item = f64>) -> f64 {
    xs.fold(0.0, f64::max)
}

/// The mean transit between an instrument of class `a` and one of class `b` on `graph` (pairs
/// of distinct instruments); 0 when either class is absent. The `hop` [`path_remaining`] takes.
pub fn mean_hop(graph: &Graph, a: NodeTraits, b: NodeTraits) -> f64 {
    let (xs, ys) = (graph.nodes_of_traits(a), graph.nodes_of_traits(b));
    let pairs: Vec<f64> =
        xs.iter().flat_map(|x| ys.iter().filter(move |y| y.id != x.id).map(move |y| graph.edge_weight(x.id, y.id))).collect();
    if pairs.is_empty() { 0.0 } else { pairs.iter().sum::<f64>() / pairs.len() as f64 }
}

/// HEFT's upward rank of every step (Topcuoglu, Hariri and Wu 2002): `rank_u(i) = w(i) + max over
/// successors j of (hop(i, j) + rank_u(j))`, with `w` the step's planned minutes (the declared
/// ones, else the class mean) and `hop` the mean transit between the two classes. A step nothing
/// follows ends the plan: it adds the hop into storage and the longest return among its plates
/// that are returned (nothing when all are discarded). Computed on the whole plan, once.
pub fn upward_ranks(plan: &Plan, hop: &dyn Fn(NodeTraits, NodeTraits) -> f64) -> Vec<f64> {
    let n = plan.steps.len();
    let mut rank = vec![0.0; n];
    for i in (0..n).rev() {
        let s = &plan.steps[i];
        let onward = (i + 1..n).filter(|&j| plan.steps[j].deps.contains(&(i as u16)));
        let tail = onward.map(|j| hop(s.class, plan.steps[j].class) + rank[j]).reduce(f64::max);
        rank[i] = s.minutes + tail.unwrap_or_else(|| exit(plan, i, hop));
    }
    rank
}

/// What follows a plan's last step `i`: the hop into storage and the longest return of its plates.
fn exit(plan: &Plan, i: usize, hop: &dyn Fn(NodeTraits, NodeTraits) -> f64) -> f64 {
    let s = &plan.steps[i];
    let back = longest(s.plates.iter().map(|&p| returning(&plan.plates[usize::from(p)])));
    if back > 0.0 { hop(s.class, STORAGE_TRAITS) + back } else { 0.0 }
}
