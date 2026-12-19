//! Does a timetable satisfy its problem? [`Problem::check`] answers with the first constraint it
//! breaks ([`Violation`]), in this order:
//!
//! 1. **Placement.** Every entry is an operation of the problem (a park, which the engine makes
//!    and no plan names, is passed over), placed once, on an instrument eligible for it; a bound
//!    or fixed operation on its own instrument.
//! 2. **Completeness.** Every operation not fixed is placed.
//! 3. **Home.** A return is on the instrument of its plate's retrieval.
//! 4. **Order.** The instruments' sequences and the precedence admit an order at all: no cycle
//!    (a timetable with one deadlocks however long anyone waits).
//! 5. **Time**, when every entry carries its planned start: each starts no earlier than its
//!    release, the instant the problem is posed, its instrument's repair and the fixed work on it,
//!    the end of each predecessor (plus the transit when a plate travels between them), and the
//!    end of the entry before it in its instrument's sequence.
//!
//! Times compare with a tolerance of a millionth of a minute (a recorded start is a sum of floats).

use crate::problem::{Problem, Status};
use crate::timetable::{Key, Timetable, Visit};

const EPS: f64 = 1e-6;

/// The first constraint a timetable breaks.
#[derive(Debug, Clone, PartialEq)]
pub enum Violation {
    /// The timetable names an entry the problem does not have.
    Unknown(Key),
    /// It places one operation twice.
    Twice(Key),
    /// It leaves an operation out.
    Missing(Key),
    /// It places an operation on an instrument that may not serve it, or a bound or fixed one
    /// away from its own.
    Ineligible { key: Key, node: usize },
    /// It places a return away from its plate's storage node.
    Home { key: Key, node: usize, home: usize },
    /// Its sequences and the precedence form a cycle through this operation.
    Cycle(Key),
    /// An operation starts before it may: `earliest` is the bound it breaks, `why` names it.
    Early { key: Key, start: f64, earliest: f64, why: &'static str },
}

impl std::fmt::Display for Violation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Violation::Unknown(k) => write!(f, "{k:?} is no operation of the problem"),
            Violation::Twice(k) => write!(f, "{k:?} is placed twice"),
            Violation::Missing(k) => write!(f, "{k:?} is not placed"),
            Violation::Ineligible { key, node } => write!(f, "{key:?} may not run on node {node}"),
            Violation::Home { key, node, home } => write!(f, "{key:?} is on node {node}, away from its storage node {home}"),
            Violation::Cycle(k) => write!(f, "the sequences and the precedence form a cycle through {k:?}"),
            Violation::Early { key, start, earliest, why } => write!(f, "{key:?} starts at {start} before {why} at {earliest}"),
        }
    }
}

/// Where each operation is placed: its instrument, its place in that sequence, its planned start.
struct Placed {
    node: Vec<Option<usize>>,
    start: Vec<Option<f64>>,
    /// Each instrument's operations, in its sequence's order.
    seqs: Vec<(usize, Vec<usize>)>,
}

impl Problem {
    /// Does `t` satisfy this problem? See the module header.
    pub fn check(&self, t: &Timetable) -> Result<(), Violation> {
        let placed = self.placed(t)?;
        self.complete(&placed)?;
        self.homes(&placed)?;
        self.acyclic(&placed)?;
        if placed.start.iter().zip(&self.ops).all(|(s, o)| s.is_some() || matches!(o.status, Status::Fixed { .. })) {
            self.timed(&placed)?;
        }
        Ok(())
    }

    /// Rule 1: each entry an operation, once, on an instrument it may use.
    fn placed(&self, t: &Timetable) -> Result<Placed, Violation> {
        let index = self.index();
        let mut placed = Placed { node: vec![None; self.ops.len()], start: vec![None; self.ops.len()], seqs: Vec::new() };
        for (&n, seq) in &t.sequences {
            let mut order = Vec::new();
            for p in seq.iter().filter(|p| p.key.visit != Visit::Park) {
                let i = *index.get(&p.key).ok_or(Violation::Unknown(p.key))?;
                self.place(&mut placed, i, n, p.start)?;
                order.push(i);
            }
            placed.seqs.push((n, order));
        }
        Ok(placed)
    }

    fn place(&self, placed: &mut Placed, i: usize, n: usize, start: Option<f64>) -> Result<(), Violation> {
        let op = &self.ops[i];
        if placed.node[i].is_some() {
            return Err(Violation::Twice(op.key));
        }
        if op.minutes(n).is_none() || op.pinned_to().is_some_and(|m| m != n) {
            return Err(Violation::Ineligible { key: op.key, node: n });
        }
        (placed.node[i], placed.start[i]) = (Some(n), start);
        Ok(())
    }

    /// Rule 2.
    fn complete(&self, placed: &Placed) -> Result<(), Violation> {
        let open = |i: &usize| placed.node[*i].is_none() && !matches!(self.ops[*i].status, Status::Fixed { .. });
        match (0..self.ops.len()).find(open) {
            Some(i) => Err(Violation::Missing(self.ops[i].key)),
            None => Ok(()),
        }
    }

    /// The instrument `i` runs on: where it is placed, else where its state has it.
    fn node_of(&self, placed: &Placed, i: usize) -> Option<usize> {
        placed.node[i].or(self.ops[i].pinned_to())
    }

    /// Rule 3.
    fn homes(&self, placed: &Placed) -> Result<(), Violation> {
        for (i, op) in self.ops.iter().enumerate() {
            let (Some(h), Some(n)) = (op.home, self.node_of(placed, i)) else { continue };
            match self.node_of(placed, h) {
                Some(home) if home != n => return Err(Violation::Home { key: op.key, node: n, home }),
                _ => {}
            }
        }
        Ok(())
    }

    /// Rule 4: Kahn's algorithm over precedence and each sequence's order.
    fn acyclic(&self, placed: &Placed) -> Result<(), Violation> {
        let mut succ: Vec<Vec<usize>> = vec![Vec::new(); self.ops.len()];
        let mut preds = vec![0usize; self.ops.len()];
        let mut edge = |a: usize, b: usize| {
            succ[a].push(b);
            preds[b] += 1;
        };
        self.ops.iter().enumerate().for_each(|(b, o)| o.after.iter().for_each(|a| edge(a.op, b)));
        placed.seqs.iter().flat_map(|(_, s)| s.windows(2)).for_each(|w| edge(w[0], w[1]));
        let mut ready: Vec<usize> = (0..self.ops.len()).filter(|&i| preds[i] == 0).collect();
        while let Some(a) = ready.pop() {
            for &b in &succ[a] {
                preds[b] -= 1;
                if preds[b] == 0 {
                    ready.push(b);
                }
            }
        }
        (0..self.ops.len()).find(|&i| preds[i] > 0).map_or(Ok(()), |i| Err(Violation::Cycle(self.ops[i].key)))
    }

    /// Each operation's end: fixed, or its planned start plus its minutes where it is placed.
    fn ends(&self, placed: &Placed) -> Vec<f64> {
        let end = |(i, op): (usize, &crate::problem::Op)| match op.status {
            Status::Fixed { end, .. } => end,
            _ => match (placed.start[i], placed.node[i]) {
                (Some(s), Some(n)) => s + op.minutes(n).unwrap_or(0.0),
                _ => f64::NAN,
            },
        };
        self.ops.iter().enumerate().map(end).collect()
    }

    /// Rule 5.
    fn timed(&self, placed: &Placed) -> Result<(), Violation> {
        let (ends, free) = (self.ends(placed), self.frees());
        for (i, start) in placed.start.iter().enumerate() {
            let (Some(s), Some(n)) = (*start, placed.node[i]) else { continue };
            if matches!(self.ops[i].status, Status::Fixed { .. }) {
                continue;
            }
            self.not_early(i, s, &self.bounds(placed, &ends, i, (n, free[n])))?;
        }
        for (_, seq) in &placed.seqs {
            for w in seq.windows(2).filter(|w| !matches!(self.ops[w[1]].status, Status::Fixed { .. })) {
                self.not_early(w[1], placed.start[w[1]].unwrap_or(0.0), &[(ends[w[0]], "the end of the entry before it on its instrument")])?;
            }
        }
        Ok(())
    }

    /// The bounds an open operation's start must meet on `n`, which is free from `free`, each
    /// with its name.
    fn bounds(&self, placed: &Placed, ends: &[f64], i: usize, (n, free): (usize, f64)) -> Vec<(f64, &'static str)> {
        let op = &self.ops[i];
        let mut out = vec![(op.release, "its release"), (free, "its instrument is free (the problem's instant, a repair, fixed work)")];
        let travel = |a: &crate::problem::After| match (a.travel, self.node_of(placed, a.op)) {
            (true, Some(m)) => self.transit(m, n),
            _ => 0.0,
        };
        out.extend(op.after.iter().map(|a| (ends[a.op] + travel(a), "the end of a predecessor, plus transit")));
        if let Status::At(m) = op.status {
            out.push((self.now + self.transit(m, n), "the instant, plus the transit from where its plates stand"));
        }
        out
    }

    fn not_early(&self, i: usize, start: f64, bounds: &[(f64, &'static str)]) -> Result<(), Violation> {
        let broken = bounds.iter().find(|(b, _)| start < b - EPS * b.abs().max(1.0));
        match broken {
            Some(&(earliest, why)) => Err(Violation::Early { key: self.ops[i].key, start, earliest, why }),
            None => Ok(()),
        }
    }
}
