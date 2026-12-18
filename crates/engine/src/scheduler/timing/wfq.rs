// Rebuild slice 8: the old `WFQScheduler` (a virtual clock that advanced per admission pick and
// one finish tag per experiment, never per step at an instrument) and its `wfq/` helpers are
// deleted; the event core runs [`Wfq`] below.

use super::super::inputs::{Input, Need};
use super::super::shares::{leaves, tickets, Lane, Lanes, GATE};
use crate::engine::core::entry::Map;
use crate::engine::core::{Entry, EntryId, ExpId, ExpView, NodeId};
use crate::scheduler::{compose, AdmitCtx, Init, PickCtx, Scheduler, Served, Session};
use rand::RngCore;

/// Weighted Fair Queueing (Demers, Keshav and Shenker, SIGCOMM 1989; Parekh and Gallager's
/// PGPS, 1993). Every instrument (and the storage gate) is a link; an experiment is a flow
/// weighted by its tickets; a step is a packet whose length is its planned minutes there. The
/// link's VIRTUAL TIME V advances with real time at rate 1 / (the tickets of the flows
/// backlogged there), the generalised-processor-sharing clock, and holds while none is. A step
/// that joins the queue at an instrument is stamped `S = max(F of the flow's last packet there,
/// V)` and `F = S + minutes / tickets`; a freed instrument serves the queued step with the
/// SMALLEST finish tag F (ties FIFO) and never interrupts it. A flow is backlogged from the
/// moment a step joins until that step ends, so the few minutes a plate spends back in storage
/// between two steps move V by those minutes, not by a whole step. A flow that arrives after a
/// pause is stamped at V: it earns no credit for the time before it came. With equal weights and
/// equal sizes the order is FIFO.
///
/// The storage gate is a link too, its packet the experiment's first planned step. Routing is
/// the neutral default (earliest start). Deterministic. Needs tickets on every experiment
/// (`inputs::reads`). Stated: V is GPS time over the flows backlogged in the real queue (a step
/// queued or in service), not the exact fluid reference's backlog (a flow whose packet the
/// fluid system would have finished already still counts until the real one ends).
#[derive(Debug, Clone, Copy, Default)]
pub struct Wfq;

impl Scheduler for Wfq {
    fn name(&self) -> &'static str {
        "wfq"
    }

    fn needs(&self) -> &'static [(Input, Need)] {
        &[(Input::Tickets, Need::Every)]
    }

    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(Tags::default())
    }
}

#[derive(Clone, Debug, Default)]
struct Tags {
    lanes: Lanes,
    /// The finish tag of each queued step, by entry.
    steps: Map<EntryId, f64>,
    /// The finish tag of each experiment's admission packet.
    gate: Map<ExpId, f64>,
}

/// Stamp a packet of `length` minutes for `v` on `lane` at `now`: its finish tag.
fn stamp(lane: &mut Lane, v: &ExpView, now: f64, length: f64) -> f64 {
    let t = tickets(v);
    lane.advance(now);
    lane.enter(v.id, t);
    let finish = lane.value(v.id).max(lane.clock) + length / t;
    lane.set(v.id, finish);
    finish
}

impl Tags {
    /// `exp`'s entry has left `node`'s link at `now`.
    fn depart(&mut self, node: NodeId, exp: ExpId, now: f64) {
        let lane = self.lanes.lane(node);
        lane.advance(now);
        lane.exit(exp);
    }
}

impl Session for Tags {
    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        compose::keyed_min(ctx, |e: &Entry, _, _| self.steps[&e.id])
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        compose::admit_min(ctx, |v: &ExpView, _| self.gate[&v.id])
    }

    fn on_join(&mut self, exp: &ExpView, now: f64) {
        let first = exp.plan.steps.first().map_or(1.0, |s| s.minutes);
        let tag = stamp(self.lanes.lane(GATE), exp, now, first);
        self.gate.insert(exp.id, tag);
    }

    fn on_admit(&mut self, exp: ExpId, now: f64) {
        self.gate.remove(&exp);
        self.depart(GATE, exp, now);
    }

    fn on_enqueue(&mut self, entry: &Entry, at: NodeId, exp: &ExpView) {
        let tag = stamp(self.lanes.lane(at), exp, entry.ready, entry.minutes);
        self.steps.insert(entry.id, tag);
    }

    fn on_complete(&mut self, served: &Served) {
        if leaves(served) {
            self.steps.remove(&served.entry.id);
            self.depart(served.node, served.entry.exp, served.end);
        }
    }

    fn on_withdraw(&mut self, entry: &Entry, at: NodeId, now: f64) {
        self.steps.remove(&entry.id);
        self.depart(at, entry.exp, now);
    }
}
