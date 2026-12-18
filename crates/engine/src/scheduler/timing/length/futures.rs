//! The order Coffman-Graham's phase 1 gives tasks, kept one FUTURE at a time (rebuild slice 10).
//!
//! A task's future is the set of its successors' futures. The labelling hands the next label to
//! the task whose decreasing sequence of successor labels is lexicographically smallest, and a
//! task that becomes eligible later always has a larger successor label than any label already
//! given, so the labelling is the sort of every task by that sequence. Tasks whose futures are
//! identical have the same sequence and SHARE a label (the paper gives them distinct labels in
//! an arbitrary order; the engine breaks that tie FIFO, Q2). The sequence compares futures
//! recursively, so the order between two tasks depends on their futures alone: another
//! experiment arriving or leaving never reorders them. Futures are interned (one id per distinct
//! future), and a new one is inserted into the order, which renumbers [`Futures::rank`] and
//! changes no comparison. The union labelling run in one piece is `cgtests.rs`'s oracle.

use crate::paths::plan::Plan;
use std::collections::HashMap;

/// Every distinct future seen, with where each stands in the order.
#[derive(Clone, Debug, Default)]
pub(super) struct Futures {
    ids: HashMap<Vec<u32>, u32>,
    /// A future's successors, largest first (by rank).
    successors: Vec<Vec<u32>>,
    /// Future ids, smallest first.
    order: Vec<u32>,
    /// A future's place in `order`, from 1 (0 is no future).
    ranks: Vec<u32>,
}

impl Futures {
    /// The label a future stands for: its place in the order, 1 for the smallest.
    pub fn label(&self, future: u32) -> f64 {
        f64::from(self.rank(future))
    }

    pub fn rank(&self, future: u32) -> u32 {
        self.ranks[future as usize]
    }

    /// The future of every step of `plan` (steps are in topological order: a step's successors
    /// have higher indices, so walking backwards sees them first).
    pub fn futures_of(&mut self, plan: &Plan) -> Vec<u32> {
        let n = plan.steps.len();
        let mut of = vec![0; n];
        for i in (0..n).rev() {
            let onward = (i + 1..n).filter(|&j| plan.steps[j].deps.contains(&(i as u16)));
            of[i] = self.intern(onward.map(|j| of[j]).collect());
        }
        of
    }

    fn intern(&mut self, mut successors: Vec<u32>) -> u32 {
        successors.sort_unstable_by_key(|&f| std::cmp::Reverse(self.rank(f)));
        if let Some(&id) = self.ids.get(&successors) {
            return id;
        }
        let id = self.successors.len() as u32;
        let seq = |s: &[u32]| s.iter().map(|&f| self.rank(f)).collect::<Vec<u32>>();
        let at = self.order.partition_point(|&o| seq(&self.successors[o as usize]) < seq(&successors));
        self.ids.insert(successors.clone(), id);
        self.successors.push(successors);
        self.order.insert(at, id);
        self.renumber();
        id
    }

    fn renumber(&mut self) {
        self.ranks.resize(self.successors.len(), 0);
        for (place, &id) in self.order.iter().enumerate() {
            self.ranks[id as usize] = place as u32 + 1;
        }
    }
}
