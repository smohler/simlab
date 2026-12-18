//! DERIVED work (issue #27, `protocol::spawn`): an experiment that a step of another releases,
//! such as the spent media a feed collects. It is not submitted at a time of its own: it ARRIVES
//! when every plate of its parent step has been performed, and from then on it is an experiment
//! like any other, with its own storage slot, admission, plates and results. Its submission is
//! that instant (for its backlog, its time to result and the rules that read it), and its
//! deadline its `due_in` after. If a plate of the parent step is never performed (it expired or
//! was given up on), there is nothing to analyze: the derived experiment is CANCELLED, never
//! arrives, and is counted in `Results.cancelled`.

use super::entry::{ExpId, Map};
use super::events::Kind;
use super::state::Core;
use crate::demand::DemandEvent;
use std::borrow::Cow;

/// Each parent step's derived experiments, its plates performed so far, the instant each derived
/// experiment arrived, and how many were cancelled.
#[derive(Clone, Debug, Default)]
pub(super) struct Derived {
    waiting: Map<(ExpId, u16), Vec<ExpId>>,
    performed: Map<(ExpId, u16), usize>,
    pub arrived: Map<ExpId, f64>,
    pub cancelled: usize,
}

impl Derived {
    /// The derived experiments of `events`, by parent step; they are not arrivals of their own.
    pub fn of(events: &[DemandEvent]) -> Self {
        let mut waiting: Map<(ExpId, u16), Vec<ExpId>> = Map::default();
        for e in events {
            if let Some(s) = e.dag.as_ref().and_then(|d| d.spawned) {
                waiting.entry((s.parent, s.step)).or_default().push(e.experiment_id);
            }
        }
        Self { waiting, ..Self::default() }
    }
}

impl Core<'_> {
    /// When `exp` was submitted: its own time, or the instant a derived experiment arrived.
    pub(super) fn submitted_at(&self, exp: ExpId) -> f64 {
        self.derived.arrived.get(&exp).copied().unwrap_or(self.demand[&exp].time)
    }

    /// `exp`'s event as the run saw it: a derived one submitted when it arrived, due after it.
    pub(super) fn event_of(&self, exp: ExpId) -> Cow<'_, DemandEvent> {
        let e = self.demand[&exp];
        match self.derived.arrived.get(&exp) {
            Some(&t) => Cow::Owned(arrived(e, t)),
            None => Cow::Borrowed(e),
        }
    }

    /// `plates` plates of step `step` of `exp` were performed (`done`) or not: derived work
    /// arrives when the step is whole, and is cancelled when one is not performed.
    pub(super) fn step_performed(&mut self, exp: ExpId, step: u16, plates: u16, done: bool) {
        if !self.derived.waiting.contains_key(&(exp, step)) {
            return;
        }
        if !done {
            let gone = self.derived.waiting.remove(&(exp, step)).expect("checked");
            (self.derived.cancelled, self.to_arrive) = (self.derived.cancelled + gone.len(), self.to_arrive - gone.len());
            return;
        }
        let count = self.derived.performed.entry((exp, step)).or_default();
        *count += usize::from(plates);
        if *count < self.exps.plan(exp).steps[step as usize].plates.len() {
            return;
        }
        for child in self.derived.waiting.remove(&(exp, step)).expect("checked") {
            self.derived.arrived.insert(child, self.now);
            let e = arrived(self.demand[&child], self.now);
            let view = self.exps.get_mut(child);
            (view.submit, view.deadline) = (e.time, e.deadline);
            self.events.push(self.now, Kind::Arrive(child));
        }
    }
}

/// A derived event as it arrived at `t`: submitted then, due its `due_in` after.
pub(super) fn arrived(e: &DemandEvent, t: f64) -> DemandEvent {
    let due_in = e.dag.as_ref().and_then(|d| d.spawned).and_then(|s| s.due_in);
    DemandEvent { time: t, deadline: due_in.map(|d| t + d), ..e.clone() }
}

/// `events` as the run saw them: each derived one submitted when it arrived (`arrived`); one
/// cancelled keeps its placeholder and has no outcome.
pub(super) fn as_run(events: &[DemandEvent], arrivals: &Map<ExpId, f64>) -> Vec<DemandEvent> {
    events.iter().map(|e| arrivals.get(&e.experiment_id).map_or_else(|| e.clone(), |&t| arrived(e, t))).collect()
}
