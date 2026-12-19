//! The problem on the solver's integer clock: TICKS of a tenth of a minute. Every duration, transit
//! and lower bound is rounded UP to a whole tick, so a timetable read back in minutes (ticks / 10)
//! meets every bound of the problem it came from.
//!
//! Each open operation's CANDIDATES are the instruments it may still use: its eligible ones, or
//! the one its state binds it to; a return's are cut to its retrieval's when that one has only one.
//! One a failure moved (`Status::At`) may use any, each no earlier than the transit from where it
//! stands ([`Grid::ready_on`]).

use simlab_planning::{Problem, Status};

/// Ticks per minute.
pub(crate) const SCALE: f64 = 10.0;

/// `minutes` in whole ticks, rounded up (a float a hair over a whole tick is that tick).
pub(crate) fn ticks(minutes: f64) -> i64 {
    (minutes * SCALE - 1e-6).ceil() as i64
}

/// The problem in ticks: see the module header.
pub(crate) struct Grid<'a> {
    pub problem: &'a Problem,
    /// When each node is first free for an open operation (the instant posed, repairs, fixed work).
    pub free: Vec<i64>,
    /// Each open operation's candidates and its ticks on each (at least one, so two operations
    /// on one instrument never share a start); empty for a fixed one.
    pub cands: Vec<Vec<(usize, i64)>>,
    /// Each fixed operation's instrument and end.
    pub fixed: Vec<Option<(usize, i64)>>,
}

impl<'a> Grid<'a> {
    pub fn new(problem: &'a Problem) -> Self {
        let free = problem.frees().into_iter().map(ticks).collect();
        let fixed = problem.ops.iter().map(|o| if let Status::Fixed { node, end, .. } = o.status { Some((node, ticks(end))) } else { None }).collect();
        let mut g = Grid { problem, free, cands: Vec::new(), fixed };
        g.cands = (0..problem.ops.len()).map(|i| g.own(i)).collect();
        for i in 0..problem.ops.len() {
            g.cands[i] = g.homed(i);
        }
        g
    }

    /// Operation `i`'s candidates by its own state.
    fn own(&self, i: usize) -> Vec<(usize, i64)> {
        let op = &self.problem.ops[i];
        let size = |m: f64| ticks(m).max(1);
        match op.status {
            Status::Fixed { .. } => Vec::new(),
            Status::Bound(n) => vec![(n, size(op.minutes(n).unwrap_or(0.0)))],
            Status::Open | Status::At(_) => op.on.iter().map(|&(n, m)| (n, size(m))).collect(),
        }
    }

    /// Operation `i`'s candidates cut to those its home can be on.
    fn homed(&self, i: usize) -> Vec<(usize, i64)> {
        let own = self.cands[i].clone();
        let Some(h) = self.problem.ops[i].home else { return own };
        let homes: Vec<usize> = match self.fixed[h] {
            Some((n, _)) => vec![n],
            None => self.cands[h].iter().map(|c| c.0).collect(),
        };
        let cut: Vec<(usize, i64)> = own.iter().copied().filter(|c| homes.contains(&c.0)).collect();
        // A state that already parts them (a return bound elsewhere) keeps its own: nothing to cut to.
        if cut.is_empty() { own } else { cut }
    }

    /// The one instrument operation `i` can be on, if there is only one.
    pub fn sole(&self, i: usize) -> Option<usize> {
        match (self.fixed[i], self.cands[i].as_slice()) {
            (Some((n, _)), _) => Some(n),
            (None, [(n, _)]) => Some(*n),
            _ => None,
        }
    }

    pub fn is_open(&self, i: usize) -> bool {
        self.fixed[i].is_none()
    }

    /// Ticks from node `from` to node `to`.
    pub fn transit(&self, from: usize, to: usize) -> i64 {
        ticks(self.problem.transit(from, to))
    }

    /// The earliest operation `i` may start anywhere: its release, and the instant posed.
    pub fn earliest(&self, i: usize) -> i64 {
        ticks(self.problem.ops[i].release.max(self.problem.now))
    }

    /// When operation `i` may start on node `n` at the earliest for the instrument and the state:
    /// `n` free, and for work a failure moved, the instant plus the transit from where it stands.
    pub fn ready_on(&self, i: usize, n: usize) -> i64 {
        self.free[n].max(self.moved(i, n))
    }

    /// For work a failure moved, the instant plus the transit from where it stands to `n`.
    pub fn moved(&self, i: usize, n: usize) -> i64 {
        match self.problem.ops[i].status {
            Status::At(m) => ticks(self.problem.now + self.problem.transit(m, n)),
            _ => i64::MIN,
        }
    }

    /// Operation `i`'s ticks on node `n` (a candidate).
    pub fn size(&self, i: usize, n: usize) -> i64 {
        self.cands[i].iter().find(|c| c.0 == n).map_or(1, |c| c.1)
    }

    /// The longest transit, in ticks.
    pub fn transit_max(&self) -> i64 {
        ticks(self.problem.within.max(self.problem.between))
    }

    /// The instruments operation `i` can be on.
    pub fn nodes(&self, i: usize) -> Vec<usize> {
        match self.fixed[i] {
            Some((n, _)) => vec![n],
            None => self.cands[i].iter().map(|c| c.0).collect(),
        }
    }

    pub fn bench(&self, n: usize) -> i64 {
        self.problem.benches[n] as i64
    }
}
