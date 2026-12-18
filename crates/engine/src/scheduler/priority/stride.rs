// Rebuild slice 8: the old `StrideScheduler` (a pass that moved once per ADMISSION pick, never per
// instrument quantum) is deleted; the event core runs [`Stride`] below.

use super::super::inputs::{Input, Need};
use super::super::shares::{leaves, tickets, Entered, Lanes, GATE};
use crate::engine::core::{Entry, ExpId, ExpView, NodeId};
use crate::scheduler::{compose, AdmitCtx, Init, PickCtx, Scheduler, Served, Session};
use rand::RngCore;

/// The stride constant L (Waldspurger and Weihl, MIT/LCS/TM-528, 1995): a client holding `t`
/// tickets has stride L / t.
const L: f64 = 10_000.0;

/// Stride scheduling (Waldspurger and Weihl, "Stride Scheduling: Deterministic Proportional-Share
/// Resource Management", 1995). Every instrument (and the storage gate) is a resource of its
/// own, and every experiment a client of it with stride L / tickets (L = 10 000) and a PASS. A
/// client that becomes backlogged there for the first time starts at `global_pass + stride`; one
/// that was away and returns keeps its distance from the global pass (dynamic participation,
/// sec. 4). An instrument that frees serves the backlogged client with the MINIMUM pass (ties
/// FIFO), and when that step ends its pass advances by its stride and the global pass by
/// L / (the backlogged tickets): one quantum is ONE STEP, charged to the experiment once per
/// served entry (a Multi group once), in the order the steps ended. Each client's service is
/// then within O(1) quanta of its exact share at every instant. The gate admits by the same
/// pass, one admission being its quantum.
///
/// Routing is the neutral default (earliest start). Deterministic: no random numbers. Needs
/// tickets on every experiment (`inputs::reads`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Stride;

impl Scheduler for Stride {
    fn name(&self) -> &'static str {
        "stride"
    }

    fn needs(&self) -> &'static [(Input, Need)] {
        &[(Input::Tickets, Need::Every)]
    }

    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(Passes::default())
    }
}

#[derive(Clone, Debug, Default)]
struct Passes {
    lanes: Lanes,
}

impl Passes {
    /// `v` is backlogged at `node` one more entry's worth.
    fn arrive(&mut self, node: NodeId, v: &ExpView) {
        let t = tickets(v);
        let lane = self.lanes.lane(node);
        match lane.enter(v.id, t) {
            Entered::Fresh => lane.set(v.id, lane.clock + L / t),
            Entered::Woke => lane.set(v.id, lane.clock + lane.remain(v.id)),
            Entered::Present => {}
        }
    }

    /// One quantum at `node` ended for `exp`: its pass and the global pass advance, and its entry
    /// leaves the backlog.
    fn quantum(&mut self, node: NodeId, exp: ExpId) {
        let lane = self.lanes.lane(node);
        lane.add(exp, L / lane.tickets_of(exp));
        lane.clock += L / lane.weight();
        lane.exit(exp);
    }
}

impl Session for Passes {
    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        compose::keyed_min(ctx, |e: &Entry, _, _| self.lanes.value(ctx.node, e.exp))
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        compose::admit_min(ctx, |v: &ExpView, _| self.lanes.value(GATE, v.id))
    }

    fn on_join(&mut self, exp: &ExpView, _now: f64) {
        self.arrive(GATE, exp);
    }

    fn on_admit(&mut self, exp: ExpId, _now: f64) {
        self.quantum(GATE, exp);
    }

    fn on_enqueue(&mut self, _entry: &Entry, at: NodeId, exp: &ExpView) {
        self.arrive(at, exp);
    }

    fn on_complete(&mut self, served: &Served) {
        match (leaves(served), served.performed) {
            (true, true) => self.quantum(served.node, served.entry.exp),
            (true, false) => self.lanes.lane(served.node).exit(served.entry.exp),
            _ => {}
        }
    }

    fn on_withdraw(&mut self, entry: &Entry, at: NodeId, _now: f64) {
        self.lanes.lane(at).exit(entry.exp);
    }
}
