//! The day as a CP-SAT model: a flexible job shop.
//!
//! - **Operations.** Each open operation has a start and an end, and ONE OPTIONAL INTERVAL per
//!   candidate instrument (its size that instrument's ticks), present exactly when its literal
//!   holds; exactly one literal holds. An operation with one candidate has one plain interval. On
//!   a candidate that is not free from the operation's earliest start (down until its repair, or
//!   busy with fixed work), the start waits for it, when that candidate is chosen.
//! - **Instruments.** `NoOverlap` over each instrument's intervals.
//! - **Home.** A return is on its retrieval's instrument (their node ids are equal).
//! - **Precedence** (`links`): each operation starts after each predecessor's end, plus the
//!   transit when a plate travels between them.
//! - **Objective.** Total time to result (the sum of each experiment's last end, over the
//!   experiments with work still to place) or the makespan (the last end).
//!
//! Every variable, auxiliary ones included, starts at its value in the starting solution.

use crate::grid::Grid;
use crate::model::{Lin, Model};
use crate::shift::Schedule;
use std::collections::BTreeMap;

/// What a plan minimises.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Objective {
    /// The total time to result: the sum of each experiment's completion.
    #[default]
    TotalTime,
    /// The makespan: when the last operation ends.
    Makespan,
}

/// An open operation's variables: start, end, and each candidate with its literal (`None` when
/// it is the only one).
#[derive(Debug, Clone)]
pub(crate) struct Vars {
    pub start: i32,
    pub end: i32,
    pub on: Vec<(usize, Option<i32>)>,
}

/// The model, each operation's variables (`None` for a fixed one) and the objective's value in
/// the starting solution.
pub(crate) struct Day {
    pub model: Model,
    pub vars: Vec<Option<Vars>>,
    pub start_objective: i64,
}

pub(crate) struct Build<'g, 'p> {
    pub g: &'g Grid<'p>,
    pub s: &'g Schedule,
    pub m: Model,
    pub vars: Vec<Option<Vars>>,
    horizon: i64,
}

/// The model of the problem `g`, starting from `s`.
pub(crate) fn build(g: &Grid, s: &Schedule, objective: Objective) -> Day {
    let mut b = Build { g, s, m: Model::default(), vars: Vec::new(), horizon: horizon(g, s) };
    let mut intervals: BTreeMap<usize, Vec<i32>> = BTreeMap::new();
    b.vars = (0..g.problem.ops.len()).map(|i| g.is_open(i).then(|| b.op(i, &mut intervals))).collect();
    intervals.into_values().filter(|ivs| ivs.len() > 1).for_each(|ivs| b.m.no_overlap(ivs));
    (0..g.problem.ops.len()).filter(|&i| g.is_open(i)).for_each(|i| b.home(i));
    (0..g.problem.ops.len()).filter(|&i| g.is_open(i)).for_each(|i| b.links(i));
    let start_objective = b.objective(objective);
    Day { model: b.m, vars: b.vars, start_objective }
}

/// A bound no start or end can need: the starting solution's last end plus, for every open
/// operation, its longest duration and the longest transit.
fn horizon(g: &Grid, s: &Schedule) -> i64 {
    let hop = g.transit_max();
    let extra: i64 = g.cands.iter().filter_map(|c| c.iter().map(|x| x.1).max()).map(|d| d + hop).sum();
    s.end.iter().copied().max().unwrap_or(0) + extra
}

impl Build<'_, '_> {
    /// Operation `i`'s variables and intervals.
    fn op(&mut self, i: usize, intervals: &mut BTreeMap<usize, Vec<i32>>) -> Vars {
        let (g, s) = (self.g, self.s);
        let sole = g.sole(i);
        let lo = sole.map_or(g.earliest(i), |n| g.earliest(i).max(g.ready_on(i, n)));
        let (start, end) = (self.m.var(lo, self.horizon, s.start[i]), self.m.var(lo, self.horizon, s.end[i]));
        let mut v = Vars { start, end, on: Vec::new() };
        for &(n, d) in &g.cands[i] {
            let lit = sole.is_none().then(|| self.m.boolean(s.node[i] == n));
            intervals.entry(n).or_default().push(self.m.interval(start, d, end, lit));
            self.wait_for(&v, (i, n), lit, lo);
            v.on.push((n, lit));
        }
        if sole.is_none() {
            self.m.exactly_one(v.on.iter().filter_map(|o| o.1).collect());
        }
        v
    }

    /// On candidate `n`, chosen by `lit`, operation `i`'s start waits until it may start there
    /// (`Grid::ready_on`), when that is after `lo`.
    fn wait_for(&mut self, v: &Vars, (i, n): (usize, usize), lit: Option<i32>, lo: i64) {
        let ready = self.g.ready_on(i, n);
        if let Some(l) = lit.filter(|_| ready > lo) {
            self.m.at_least_zero(&Lin::var(v.start).minus(&Lin::constant(ready)), &[l]);
        }
    }

    /// `f` of the instrument operation `i` is on, as an expression: a constant when it has one,
    /// else the sum over its candidates of `f(node) * literal`.
    pub fn of_node(&self, i: usize, f: impl Fn(usize) -> i64) -> Lin {
        match (self.g.sole(i), &self.vars[i]) {
            (Some(n), _) => Lin::constant(f(n)),
            (None, Some(v)) => Lin { terms: v.on.iter().map(|&(n, l)| (l.expect("a literal"), f(n))).collect(), offset: 0 },
            (None, None) => unreachable!("a fixed operation has one instrument"),
        }
    }

    /// Operation `i`'s end, as an expression.
    pub fn end(&self, i: usize) -> Lin {
        match (&self.vars[i], self.g.fixed[i]) {
            (Some(v), _) => Lin::var(v.end),
            (None, Some((_, end))) => Lin::constant(end),
            (None, None) => unreachable!("an operation is open or fixed"),
        }
    }

    /// A return on its retrieval's instrument.
    fn home(&mut self, i: usize) {
        let Some(h) = self.g.problem.ops[i].home else { return };
        if self.g.sole(i).is_some() && self.g.sole(h).is_some() {
            return;
        }
        let same = self.of_node(i, |n| n as i64).minus(&self.of_node(h, |n| n as i64));
        self.m.within(&same, &[0, 0], &[]);
    }

    /// The objective; its value in the starting solution.
    fn objective(&mut self, objective: Objective) -> i64 {
        let open: Vec<usize> = (0..self.vars.len()).filter(|&i| self.vars[i].is_some()).collect();
        let groups: Vec<Vec<usize>> = match objective {
            Objective::Makespan => vec![open],
            Objective::TotalTime => self.experiments().into_values().filter(|ops| ops.iter().any(|&i| self.vars[i].is_some())).collect(),
        };
        let mut terms = Vec::new();
        for ops in groups.into_iter().filter(|ops| !ops.is_empty()) {
            let at = ops.iter().map(|&i| self.s.end[i]).max().unwrap_or(0);
            let c = self.m.var(0, self.horizon, at);
            self.m.max_of(c, &ops.iter().map(|&i| self.end(i)).collect::<Vec<_>>());
            terms.push(c);
        }
        let total = terms.iter().map(|&c| self.m.hint_of(c)).sum();
        self.m.minimize(terms);
        total
    }

    /// Each experiment's operations.
    fn experiments(&self) -> BTreeMap<usize, Vec<usize>> {
        let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        self.g.problem.ops.iter().enumerate().for_each(|(i, o)| out.entry(o.key.exp).or_default().push(i));
        out
    }
}
