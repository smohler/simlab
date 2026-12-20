//! Where an entry may be inserted without the plan waiting on itself.
//!
//! An instrument following a plan stays idle for the entry its sequence serves next. Inserting
//! `x` before an entry that `x` itself must wait for (an ANCESTOR of `x`, through precedence and
//! the instruments' sequences), or after one that must wait for `x` (a DESCENDANT), closes a cycle:
//! the day deadlocks however long anyone waits. In a sequence (a chain) a plan with no cycle has
//! its ancestors of `x` before its descendants of `x`, so the places left form one window, never
//! empty on an instrument whose sequence is ancestors, then anything, then descendants. The graph
//! is `Problem::check`'s (rule 4): precedence and every sequence's order, started work included.

use crate::problem::Problem;
use crate::timetable::{Key, Planned, Timetable, Visit};
use std::collections::HashMap;

/// The precedence among a problem's operations, both ways.
pub(super) struct Precedence {
    preds: Vec<Vec<usize>>,
    succs: Vec<Vec<usize>>,
}

impl Precedence {
    pub fn of(problem: &Problem) -> Self {
        let mut succs = vec![Vec::new(); problem.ops.len()];
        let preds: Vec<Vec<usize>> = problem.ops.iter().map(|o| o.after.iter().map(|a| a.op).collect()).collect();
        preds.iter().enumerate().for_each(|(b, ps)| ps.iter().for_each(|&a| succs[a].push(b)));
        Self { preds, succs }
    }
}

/// The ancestors and descendants of one operation, by operation index.
pub(super) struct Reach {
    ancestor: Vec<bool>,
    descendant: Vec<bool>,
}

impl Reach {
    /// `x`'s, in `plan` (where `x` is placed nowhere).
    pub fn of(precedence: &Precedence, plan: &Timetable, index: &HashMap<Key, usize>, x: usize) -> Self {
        let (next, prev) = chains(plan, index);
        let n = precedence.preds.len();
        let ancestor = walk(n, x, |o, out| out.extend(precedence.preds[o].iter().chain(prev.get(&o))));
        let descendant = walk(n, x, |o, out| out.extend(precedence.succs[o].iter().chain(next.get(&o))));
        Self { ancestor, descendant }
    }

    /// The places in `seq` where `x` may go, as `(lo, hi)`, both included: after every ancestor and
    /// every entry `started` says is under way or done, before every descendant.
    pub fn window(&self, seq: &[Planned], index: &HashMap<Key, usize>, started: impl Fn(usize) -> bool) -> (usize, usize) {
        let op = |p: &Planned| index.get(&p.key).copied();
        let lo = seq.iter().rposition(|p| op(p).is_some_and(|o| self.ancestor[o] || started(o))).map_or(0, |j| j + 1);
        let hi = seq.iter().position(|p| op(p).is_some_and(|o| self.descendant[o])).unwrap_or(seq.len());
        (lo, hi)
    }
}

/// Each sequence's order as edges between operations (a park, which no problem names, left out):
/// the entry after each, and the entry before each.
fn chains(plan: &Timetable, index: &HashMap<Key, usize>) -> (HashMap<usize, usize>, HashMap<usize, usize>) {
    let (mut next, mut prev) = (HashMap::new(), HashMap::new());
    for seq in plan.sequences.values() {
        let ops: Vec<usize> = seq.iter().filter(|p| p.key.visit != Visit::Park).filter_map(|p| index.get(&p.key).copied()).collect();
        for w in ops.windows(2) {
            next.insert(w[0], w[1]);
            prev.insert(w[1], w[0]);
        }
    }
    (next, prev)
}

/// Every operation reached from `from` (itself excluded) by `step`, over `n` operations.
fn walk(n: usize, from: usize, step: impl Fn(usize, &mut Vec<usize>)) -> Vec<bool> {
    let (mut seen, mut todo, mut out) = (vec![false; n], vec![from], Vec::new());
    while let Some(o) = todo.pop() {
        out.clear();
        step(o, &mut out);
        for &m in &out {
            if !seen[m] {
                seen[m] = true;
                todo.push(m);
            }
        }
    }
    seen[from] = false;
    seen
}
