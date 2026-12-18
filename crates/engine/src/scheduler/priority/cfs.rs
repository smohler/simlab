// Rebuild slice 8: the old `CFSScheduler` (a proxy charged per admission pick, never the minutes an
// instrument was held) is deleted; the event core runs [`Cfs`] below.

use super::super::inputs::{Input, Need};
use super::super::shares::{leaves, tickets, Entered, Lanes, GATE};
use crate::engine::core::{Entry, ExpId, ExpView, NodeId};
use crate::scheduler::{compose, AdmitCtx, Init, PickCtx, Scheduler, Served, Session};
use rand::RngCore;

/// Linux's NICE_0_LOAD: the weight at which vruntime runs at the speed of real time.
const NICE_0: f64 = 1024.0;

/// The Completely Fair Scheduler (Molnar, Linux 2.6.23, 2007; `Documentation/scheduler/
/// sched-design-CFS.rst`). Every instrument (and the storage gate) keeps one VRUNTIME per
/// experiment. When a step ends, the experiment's vruntime advances by the REAL minutes the
/// instrument held for it x 1024 / weight, the weight being its tickets; a Multi group is
/// charged once. A freed instrument serves the waiting experiment with the SMALLEST vruntime
/// (ties FIFO), so over any interval in which experiments stay backlogged, instrument minutes
/// are proportional to weight. `min_vruntime` is the least vruntime of the backlogged clients and
/// never moves back; an experiment that becomes backlogged is placed at
/// `max(own vruntime, min_vruntime)` (`place_entity`; Linux's sleeper credit,
/// `min_vruntime - sched_latency/2`, is not given), and one never seen there starts one slice
/// later still (START_DEBIT: that step's minutes x 1024 / weight), so a newcomer neither
/// monopolises the instrument nor jumps the queue. The gate admits by the same vruntime, one
/// admission being a unit slice.
///
/// Stated lab adaptation: a time slice is one step and a running step is never interrupted, so
/// preemption happens only between steps. Routing is the neutral default (earliest start).
/// Deterministic. Needs tickets (the weight) on every experiment (`inputs::reads`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Cfs;

impl Scheduler for Cfs {
    fn name(&self) -> &'static str {
        "cfs"
    }

    fn needs(&self) -> &'static [(Input, Need)] {
        &[(Input::Tickets, Need::Every)]
    }

    fn session(&self, _init: &Init) -> Box<dyn Session> {
        Box::new(Runtimes::default())
    }
}

/// Virtual minutes: `minutes` of service at weight `t`.
fn virtual_minutes(minutes: f64, t: f64) -> f64 {
    minutes * NICE_0 / t
}

#[derive(Clone, Debug, Default)]
struct Runtimes {
    lanes: Lanes,
}

impl Runtimes {
    /// `v` is backlogged at `node` one more entry's worth, whose step takes `minutes` there.
    fn arrive(&mut self, node: NodeId, v: &ExpView, minutes: f64) {
        let t = tickets(v);
        let lane = self.lanes.lane(node);
        match lane.enter(v.id, t) {
            Entered::Fresh => lane.set(v.id, lane.clock + virtual_minutes(minutes, t)),
            Entered::Woke => lane.set(v.id, lane.value(v.id).max(lane.clock)),
            Entered::Present => {}
        }
    }

    /// `exp` held `node` for `minutes`: its vruntime pays, `min_vruntime` follows the least
    /// backlogged one, and the entry leaves the backlog.
    fn charge(&mut self, node: NodeId, exp: ExpId, minutes: f64) {
        let lane = self.lanes.lane(node);
        lane.add(exp, virtual_minutes(minutes, lane.tickets_of(exp)));
        lane.clock = lane.clock.max(lane.least().unwrap_or(lane.clock));
        lane.exit(exp);
    }
}

impl Session for Runtimes {
    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        compose::keyed_min(ctx, |e: &Entry, _, _| self.lanes.value(ctx.node, e.exp))
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        compose::admit_min(ctx, |v: &ExpView, _| self.lanes.value(GATE, v.id))
    }

    fn on_join(&mut self, exp: &ExpView, _now: f64) {
        self.arrive(GATE, exp, 1.0);
    }

    fn on_admit(&mut self, exp: ExpId, _now: f64) {
        self.charge(GATE, exp, 1.0);
    }

    fn on_enqueue(&mut self, entry: &Entry, at: NodeId, exp: &ExpView) {
        self.arrive(at, exp, entry.minutes);
    }

    fn on_complete(&mut self, served: &Served) {
        match (leaves(served), served.performed) {
            (true, true) => self.charge(served.node, served.entry.exp, served.minutes),
            (true, false) => self.lanes.lane(served.node).exit(served.entry.exp),
            _ => {}
        }
    }

    fn on_withdraw(&mut self, entry: &Entry, at: NodeId, _now: f64) {
        self.lanes.lane(at).exit(entry.exp);
    }
}
