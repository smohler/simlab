//! The STARTING SOLUTION: a timetable right-shifted onto the solver's clock, so the search begins
//! from a complete, feasible day and only improves on it.
//!
//! The open operations are taken one at a time, each the earliest-planned of those whose
//! predecessors are all placed (planned start, then place in its instrument's sequence, then
//! index; an operation the timetable does not name comes after every one it does). Each goes on
//! the instrument the timetable routes it to (its home's for a return; its candidate that ends it
//! earliest when the timetable names none it may use) and starts as early as its release, its
//! instrument (after the work placed on it before) and its predecessors' ends plus transit allow.
//! Without a timetable it is the same pass in the problem's own order. Never deadlocks: only
//! precedence orders the pass, and an instrument's sequence is the order it was placed in.

use crate::grid::{Grid, ticks};
use simlab_planning::Timetable;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Every operation's instrument, start and end in ticks (a fixed one's start is its end: only its
/// end and instrument bind anything).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Schedule {
    pub node: Vec<usize>,
    pub start: Vec<i64>,
    pub end: Vec<i64>,
}

/// The order key of each operation, and the instrument the timetable routes it to.
fn preferences(g: &Grid, start: Option<&Timetable>) -> (Vec<(i64, usize)>, Vec<Option<usize>>) {
    let n = g.problem.ops.len();
    let (mut prio, mut route) = (vec![(i64::MAX, usize::MAX); n], vec![None; n]);
    let index = g.problem.index();
    for (&node, seq) in start.map(|t| &t.sequences).into_iter().flatten() {
        for (pos, p) in seq.iter().enumerate() {
            if let Some(&i) = index.get(&p.key) {
                prio[i] = (p.start.map_or(i64::MAX, ticks), pos);
                route[i] = Some(node);
            }
        }
    }
    (prio, route)
}

/// Each operation's open successors, and how many open predecessors each open one waits for.
fn graph(g: &Grid) -> (Vec<Vec<usize>>, Vec<usize>) {
    let n = g.problem.ops.len();
    let (mut succ, mut waits) = (vec![Vec::new(); n], vec![0usize; n]);
    for (b, op) in g.problem.ops.iter().enumerate().filter(|(b, _)| g.is_open(*b)) {
        for a in op.after.iter().filter(|a| g.is_open(a.op)) {
            succ[a.op].push(b);
            waits[b] += 1;
        }
    }
    (succ, waits)
}

/// The open operations in pass order: see the module header.
fn order(g: &Grid, prio: &[(i64, usize)]) -> Vec<usize> {
    let n = g.problem.ops.len();
    let (succ, mut waits) = graph(g);
    let mut ready: BinaryHeap<_> = (0..n).filter(|&i| g.is_open(i) && waits[i] == 0).map(|i| Reverse((prio[i], i))).collect();
    let mut out = Vec::with_capacity(n);
    while let Some(Reverse((_, a))) = ready.pop() {
        out.push(a);
        for &b in &succ[a] {
            waits[b] -= 1;
            if waits[b] == 0 {
                ready.push(Reverse((prio[b], b)));
            }
        }
    }
    out
}

struct Pass<'g, 'p> {
    g: &'g Grid<'p>,
    s: Schedule,
    /// When each instrument is free after the work placed on it so far.
    free: Vec<i64>,
}

impl Pass<'_, '_> {
    /// The earliest operation `i` can start on node `n`.
    fn ready_at(&self, i: usize, n: usize) -> i64 {
        let after = self.g.problem.ops[i].after.iter();
        let preds = after.map(|a| self.s.end[a.op] + if a.travel { self.g.transit(self.s.node[a.op], n) } else { 0 });
        preds.fold(self.g.earliest(i).max(self.free[n]).max(self.g.moved(i, n)), i64::max)
    }

    /// Where operation `i` goes: its home's instrument, else its route, else where it ends first.
    fn pick(&self, i: usize, route: Option<usize>) -> usize {
        let may = |n: usize| self.g.cands[i].iter().any(|c| c.0 == n);
        let home = self.g.problem.ops[i].home.map(|h| self.s.node[h]);
        match home.or(route).filter(|&n| may(n)) {
            Some(n) => n,
            None => self.g.cands[i].iter().min_by_key(|&&(n, d)| (self.ready_at(i, n) + d, n)).expect("a candidate").0,
        }
    }

    fn place(&mut self, i: usize, n: usize) {
        let start = self.ready_at(i, n);
        (self.s.node[i], self.s.start[i], self.s.end[i]) = (n, start, start + self.g.size(i, n));
        self.free[n] = self.s.end[i];
    }
}

/// The starting solution: see the module header.
pub(crate) fn shift(g: &Grid, start: Option<&Timetable>) -> Schedule {
    let n = g.problem.ops.len();
    let mut s = Schedule { node: vec![usize::MAX; n], start: vec![0; n], end: vec![0; n] };
    for (i, f) in g.fixed.iter().enumerate() {
        if let Some((node, end)) = *f {
            (s.node[i], s.start[i], s.end[i]) = (node, end, end);
        }
    }
    let (prio, route) = preferences(g, start);
    let mut pass = Pass { g, s, free: g.free.clone() };
    for i in order(g, &prio) {
        let n = pass.pick(i, route[i]);
        pass.place(i, n);
    }
    pass.s
}
