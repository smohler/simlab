//! INSERTION REPAIR of a followed plan at a failure: only the failed instrument's work moves, each
//! entry to where inserting it costs least, and the rest of the plan stays as it is.
//!
//! Instrument `i` fails at the instant the problem is posed and is down until its repair:
//! 1. **Displaced work** (`M`): every entry the plan gives `i` that has not started (the one
//!    whose service failed, those queued at `i` or on their way to it, those not yet ready), in
//!    `i`'s sequence order. A storage visit (retrieval, park, return), which happens at its
//!    plate's own storage node, never moves.
//! 2. **Candidates.** For each `x` of `M` in turn: every instrument `i'` that may serve it (its
//!    eligible instruments, `Op::on`: its class and type), `i` itself included, available from its
//!    repair, and every place in the remaining (not started) sequence of `i'`, projected with
//!    planned minutes ([`line`]): each entry `y` starts at `max(alpha_y, end of the one before)`,
//!    `alpha_y` its current planned start; `alpha_x` is the later of when `x` is ready and the
//!    instant, plus the transit to `i'` (from where its plates stand, or from each predecessor's
//!    instrument at its planned end). A place that would close a cycle ([`reach`]) is no candidate.
//! 3. **Cost** `w_x C_x + sum over later y of w_y d_y`, `C_x` its projected completion, `d_y` the
//!    delay it gives `y`, absorbed by the idle gaps; `w_j` the weight of the entry's experiment
//!    (the engine's: the reciprocal of its priced remaining work). `x` goes to the least cost
//!    (ties: the earliest projected start, then the lowest instrument id, then the earliest place),
//!    that sequence's starts are projected again, and the next entry of `M` sees it.
//! 4. Nothing else changes: no other entry moves, and the admission order stays.
//!
//! With several instruments failing at one instant, each is repaired in turn, by node id.

mod line;
mod reach;

use crate::problem::{Budget, Planner, Problem, Status};
use crate::timetable::{Key, Planned, Timetable};
use line::{Cost, Entry, Line};
use reach::{Precedence, Reach};
use std::collections::HashMap;

/// The insertion repair: see the module header.
pub struct Insertion<'w> {
    /// The instruments that failed at the instant the problem is posed.
    pub failed: Vec<usize>,
    /// Each experiment's weight, by experiment id.
    pub weight: &'w dyn Fn(usize) -> f64,
}

impl Planner for Insertion<'_> {
    /// The plan `start` repaired (an empty one when none is given); it takes no time to speak of.
    fn plan(&self, problem: &Problem, start: Option<&Timetable>, _budget: Budget) -> Timetable {
        let mut repair = Repair::new(problem, start.cloned().unwrap_or_default(), self.weight);
        let mut failed = self.failed.clone();
        failed.sort_unstable();
        failed.dedup();
        failed.into_iter().for_each(|i| repair.instrument(i));
        repair.plan
    }
}

/// Where an entry goes: the instrument, its place in that whole sequence, and what it costs there.
#[derive(Debug, Clone, Copy)]
struct Choice {
    node: usize,
    at: usize,
    cost: Cost,
}

impl Choice {
    /// The least cost first; ties to the earliest start, then the lowest instrument id.
    fn order(&self, other: &Choice) -> std::cmp::Ordering {
        let (a, b) = (self.cost, other.cost);
        a.cost.total_cmp(&b.cost).then(a.start.total_cmp(&b.start)).then(self.node.cmp(&other.node))
    }
}

/// One repair as it is made.
struct Repair<'p> {
    problem: &'p Problem,
    index: HashMap<Key, usize>,
    precedence: Precedence,
    frees: Vec<f64>,
    weight: &'p dyn Fn(usize) -> f64,
    plan: Timetable,
    /// Each operation's instrument and planned start in the plan, by operation index.
    placed: Vec<Option<(usize, Option<f64>)>>,
}

impl<'p> Repair<'p> {
    fn new(problem: &'p Problem, plan: Timetable, weight: &'p dyn Fn(usize) -> f64) -> Self {
        let index = problem.index();
        let mut placed = vec![None; problem.ops.len()];
        for (&n, seq) in &plan.sequences {
            seq.iter().filter_map(|p| Some((*index.get(&p.key)?, p.start))).for_each(|(o, s)| placed[o] = Some((n, s)));
        }
        let (precedence, frees) = (Precedence::of(problem), problem.frees());
        Self { problem, index, precedence, frees, weight, plan, placed }
    }

    /// Instrument `i` failed: its displaced work, each entry placed in turn.
    fn instrument(&mut self, i: usize) {
        self.displace(i).into_iter().for_each(|o| self.place(o, i));
    }

    /// `i`'s entries that have not started and may move, taken out of its sequence, in its order.
    fn displace(&mut self, i: usize) -> Vec<usize> {
        let seq = self.plan.sequence(i).to_vec();
        let moved: Vec<usize> = seq.iter().filter_map(|p| self.index.get(&p.key).copied()).filter(|&o| self.movable(o)).collect();
        let keys: Vec<Key> = moved.iter().map(|&o| self.problem.ops[o].key).collect();
        if let Some(s) = self.plan.sequences.get_mut(&i) {
            s.retain(|p| !keys.contains(&p.key));
        }
        moved.iter().for_each(|&o| self.placed[o] = None);
        moved
    }

    /// Not started, and not a storage visit.
    fn movable(&self, o: usize) -> bool {
        let op = &self.problem.ops[o];
        !op.key.visit.pinned() && matches!(op.status, Status::Open | Status::At(_))
    }

    fn started(&self, o: usize) -> bool {
        matches!(self.problem.ops[o].status, Status::Fixed { .. })
    }

    /// Operation `o` goes where it costs least (on `failed`, at its end, should no place be open:
    /// a plan with no cycle always leaves one there).
    fn place(&mut self, o: usize, failed: usize) {
        let reach = Reach::of(&self.precedence, &self.plan, &self.index, o);
        let choices = self.problem.ops[o].on.iter().filter_map(|&(n, minutes)| self.best_on(o, (n, minutes), &reach));
        let fallback = || Choice { node: failed, at: self.plan.sequence(failed).len(), cost: Cost { start: self.frees[failed], cost: 0.0 } };
        let choice = choices.min_by(Choice::order).unwrap_or_else(fallback);
        self.insert(o, choice);
    }

    /// The least-cost place for `o` on instrument `n`, where it takes `minutes`, if one is open.
    fn best_on(&self, o: usize, (n, minutes): (usize, f64), reach: &Reach) -> Option<Choice> {
        let line = self.line(n);
        let (lo, hi) = reach.window(self.plan.sequence(n), &self.index, |m| self.started(m));
        let x = Entry { alpha: self.ready(o, n), minutes, weight: self.weigh(o) };
        let open = (0..=line.count()).filter(|&k| (lo..=hi).contains(&line.place(k)));
        let costs = open.map(|k| (k, line.cost(k, &x)));
        let best = costs.min_by(|a, b| a.1.cost.total_cmp(&b.1.cost).then(a.1.start.total_cmp(&b.1.start)).then(a.0.cmp(&b.0)))?;
        Some(Choice { node: n, at: line.place(best.0), cost: best.1 })
    }

    /// `n`'s remaining entries, projected.
    fn line(&self, n: usize) -> Line {
        let mut line = Line { free: self.frees[n], len: self.plan.sequence(n).len(), ..Line::default() };
        for (j, p) in self.plan.sequence(n).iter().enumerate() {
            let Some(&o) = self.index.get(&p.key).filter(|&&o| !self.started(o)) else { continue };
            line.at.push(j);
            line.weight.push(self.weigh(o));
            line.alpha.push(p.start.unwrap_or(f64::NEG_INFINITY));
            line.minutes.push(self.problem.ops[o].minutes(n).unwrap_or(0.0));
        }
        line.project();
        line
    }

    fn weigh(&self, o: usize) -> f64 {
        (self.weight)(self.problem.ops[o].key.exp)
    }

    /// The earliest `o` can be at `n`: its release and the instant; from where its plates stand,
    /// the transit; after each predecessor's end (fixed, or planned), with the transit when its
    /// plates travel from there, never before the instant.
    fn ready(&self, o: usize, n: usize) -> f64 {
        let (op, now) = (&self.problem.ops[o], self.problem.now);
        let mut alpha = now.max(op.release);
        if let Status::At(from) = op.status {
            alpha = alpha.max(now + self.problem.transit(from, n));
        }
        for a in &op.after {
            let Some((m, end)) = self.end_of(a.op) else { continue };
            alpha = alpha.max(end.max(now) + if a.travel { self.problem.transit(m, n) } else { 0.0 });
        }
        alpha
    }

    /// Operation `o`'s instrument and end: fixed, or its planned start plus its minutes there.
    fn end_of(&self, o: usize) -> Option<(usize, f64)> {
        let op = &self.problem.ops[o];
        if let Status::Fixed { node, end, .. } = op.status {
            return Some((node, end));
        }
        let (n, start) = self.placed[o]?;
        Some((n, start? + op.minutes(n)?))
    }

    /// `o` placed as `choice` says, and that instrument's remaining starts projected again.
    fn insert(&mut self, o: usize, choice: Choice) {
        let key = self.problem.ops[o].key;
        let seq = self.plan.sequences.entry(choice.node).or_default();
        seq.insert(choice.at.min(seq.len()), Planned { key, start: Some(choice.cost.start) });
        self.placed[o] = Some((choice.node, Some(choice.cost.start)));
        self.restart(choice.node);
    }

    /// Each remaining entry of `n` takes its projected start.
    fn restart(&mut self, n: usize) {
        let line = self.line(n);
        let seq = self.plan.sequences.get_mut(&n).expect("an instrument that was just given an entry");
        for (k, &j) in line.at.iter().enumerate() {
            seq[j].start = Some(line.start[k]);
            self.placed[self.index[&seq[j].key]] = Some((n, seq[j].start));
        }
    }
}

#[cfg(test)]
mod tests;
