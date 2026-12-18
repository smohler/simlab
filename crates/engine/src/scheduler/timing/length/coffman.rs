//! Coffman-Graham on the event core (rebuild slice 10). The old `CoffmanScheduler` (admission on
//! `steps + 3`, placement on the earliest-free instrument) is deleted.

use super::futures::Futures;
use crate::engine::core::entry::Map;
use crate::engine::core::{Entry, ExpId, ExpView};
use crate::scheduler::{compose, AdmitCtx, Init, PickCtx, Scheduler, Session};
use rand::RngCore;

/// Coffman-Graham (Coffman and Graham, "Optimal scheduling for two-processor systems", Acta
/// Informatica 1, 1972). Phase 1 LABELS the tasks, sinks first: each next label goes to the task
/// whose successors are all labelled and whose decreasing sequence of successor labels is
/// lexicographically smallest. Phase 2 is list scheduling: whenever an instrument frees, it serves
/// the waiting task with the HIGHEST label (ties FIFO), so a task with a long chain still ahead of
/// it starts before independent short work.
///
/// Lab mapping, stated: a task is a step of an experiment's plan, and the DAG labelled is the UNION
/// of every experiment in the system. A task's place in that labelling depends only on its own
/// future (the successors it still has, and theirs): the next label always goes to the smallest
/// sequence, and a task that becomes eligible later has a larger successor label than any already
/// given, so its sequence is larger too. So the labelling is the sort of all tasks by that
/// sequence, and two tasks of different experiments compare by their futures alone (`futures.rs`
/// keeps the order, one entry per distinct future); the numbers shift as new shapes arrive, the
/// order never does. Tasks with identical futures share one label (the paper gives them distinct
/// labels in an arbitrary order), and that tie is served FIFO (Q2). The theory assumes
/// identical processors and unit-time tasks, so the labels order steps by DAG structure only:
/// they ignore minutes and instrument speed. A retrieval, park or return carries the label of the
/// step it leads to or came from, and storage admits the experiment whose first step has the
/// highest label. Routing is the neutral default (earliest start). A running step is never
/// interrupted.
#[derive(Debug, Clone, Copy, Default)]
pub struct Coffman;

impl Scheduler for Coffman {
    fn name(&self) -> &'static str {
        "coffman"
    }

    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(Labelled::default())
    }
}

#[derive(Clone, Default)]
struct Labelled {
    order: Futures,
    /// Each live experiment's future, per step.
    futures: Map<ExpId, Vec<u32>>,
}

impl Labelled {
    fn label(&self, e: &Entry) -> f64 {
        let of = self.futures.get(&e.exp).expect("an entry of an experiment that joined");
        of.get(usize::from(e.step)).map_or(0.0, |&f| self.order.label(f))
    }

    /// The highest label among the steps nothing precedes: where the experiment starts.
    fn first(&self, v: &ExpView) -> f64 {
        let of = self.futures.get(&v.id).expect("an experiment that joined");
        let roots = v.plan.steps.iter().zip(of).filter(|(s, _)| s.deps.is_empty());
        roots.map(|(_, &f)| self.order.label(f)).fold(0.0, f64::max)
    }
}

impl Session for Labelled {
    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        // `this`, not `self`, inside the closure: the cohesion metric reads `self.label(..)` in a
        // closure as a field of its own.
        let this = self;
        compose::keyed_max(ctx, |e, _, _| this.label(e))
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        let this = self;
        compose::admit_max(ctx, |v, _| this.first(v))
    }

    fn on_join(&mut self, exp: &ExpView, _now: f64) {
        self.futures.insert(exp.id, self.order.futures_of(&exp.plan));
    }

    fn on_leave(&mut self, exp: ExpId, _now: f64) {
        self.futures.remove(&exp);
    }
}
