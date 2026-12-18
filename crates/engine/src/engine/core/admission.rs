//! Storage, from admission to a plate's end (rebuild slice 5a2, ENGINE_PLAN 1.2 events c and e).
//!
//! **Admission.** The gate (`gate.rs`: head-of-line, no backfill, the oversized exception, the
//! `may_admit` barrier) is asked after every instant's events. An admitted experiment's plates
//! each take a slot: the rule routes each one (`Visit::Retrieve`) over the storage nodes with a
//! free slot, transit 0 (a plate entering the lab is nowhere yet; `origin` names the first
//! candidate). Its Retrieve then joins that node's queue: the storage robot serves one at a time.
//! An owed plate (oversized experiment) gets its slot when one of its siblings releases one.
//!
//! **A plate's end.** A finished plate travels back to its own storage node and joins its queue
//! as a Return; its slot is released when that Return completes. A plate its plan discards goes
//! to the NEAREST chute (lowest id on a tie), which has no queue and costs no time: disposal is an
//! instantaneous `Devices::peek` (S-139), and its slot is released then. The experiment finishes
//! when every plate is back in storage or disposed of.

use super::entry::{ExpId, Job, NodeId, Visit};
use super::gate::{Admission, Asks};
use super::progress::Track;
use super::record::NO_HOME;
use super::state::Core;
use crate::graph::TRASH_TRAITS;
use crate::scheduler::AdmitCtx;
use crate::transport::Operation;

impl<'a> Core<'a> {
    /// Admit while the gate lets anyone in. True if anyone entered.
    pub(super) fn admit_all(&mut self) -> bool {
        let mut any = false;
        while let Some(a) = self.next_admission() {
            self.admitted(a);
            any = true;
        }
        any
    }

    fn next_admission(&mut self) -> Option<Admission> {
        let Core { gate, slots, session, exps, rng, now, graph, demand, cells, .. } = self;
        let plates = |e: ExpId| exps.get(e).plates as usize;
        let mut pick = |backlog: &[ExpId], free_slots: usize| session.admit(&AdmitCtx { now: *now, backlog, free_slots, exps }, &mut *rng);
        let may = |n: usize| session.may_admit(n);
        let room = |e: ExpId| super::cells::room(graph, slots, cells, zone(demand[&e]));
        gate.next(slots, &mut Asks { plates: &plates, pick: &mut pick, may: &may, room: &room })
    }

    /// May `exp` use `node`: its zone (issue #30), and on a zone built more than once, the copy
    /// it was placed in (`cells`)?
    pub(super) fn in_zone(&self, exp: ExpId, node: NodeId) -> bool {
        let ops = &self.graph.nodes[node].ops;
        let zone = self.zone_of(exp);
        ops.admits(zone) && (zone.is_none() || ops.copy.is_none_or(|k| self.cells.copy_of(exp) == Some(k)))
    }

    /// The zone `exp` is kept in, if it names one.
    pub(super) fn zone_of(&self, exp: ExpId) -> Option<&'a str> {
        zone(self.demand[&exp])
    }

    /// `a.exp` entered: its record, its progress, and a slot for each plate the gate gave room.
    fn admitted(&mut self, a: Admission) {
        self.session.on_admit(a.exp, self.now);
        let plan = self.exps.plan(a.exp);
        let n = plan.plates.len();
        self.record.open(self.exps.get(a.exp), self.now);
        let submit = self.submitted_at(a.exp);
        self.tracks.insert(a.exp, Track::new(plan, vec![NO_HOME; n]).submitted(submit));
        self.homes.insert(a.exp, vec![None; n]);
        self.place(&a);
        (0..a.slotted as u16).for_each(|p| self.take_slot(a.exp, p));
    }

    /// The rule picks plate `plate`'s storage node among those with a free slot in its zone (and
    /// its copy).
    fn take_slot(&mut self, exp: ExpId, plate: u16) {
        let free: Vec<NodeId> = self.slots.free_nodes().into_iter().filter(|&n| self.in_zone(exp, n)).collect();
        let job = self.storage_job(exp, plate, Visit::Retrieve, free[0]);
        let cands = self.candidates(job.exp, &free, |_| 0.0, |n| self.minutes_for(job, n));
        let node = self.ask(job, free[0], &cands);
        self.session.on_route(&Job { from: node, ..job }, node, self.now);
        self.slots.take(node);
        self.place_plate(exp, plate, node);
    }

    /// Plate `plate` keeps its slot at `node`, and its retrieval joins that node's queue.
    fn place_plate(&mut self, exp: ExpId, plate: u16, node: NodeId) {
        self.homes.get_mut(&exp).expect("admitted")[plate as usize] = Some(node);
        self.tracks.get_mut(&exp).expect("admitted").place(plate, node);
        self.record.place(exp, plate, node);
        let job = self.storage_job(exp, plate, Visit::Retrieve, node);
        let minutes = self.minutes_for(job, node);
        self.send(self.now, job, node, minutes);
    }

    /// Plate `plate`, finished at `origin`, goes back to its own storage node.
    pub(super) fn go_home(&mut self, exp: ExpId, plate: u16, origin: NodeId) {
        let home = self.home(exp, plate);
        let job = self.storage_job(exp, plate, Visit::Return, origin);
        let minutes = self.minutes_for(job, home);
        self.send(self.now + self.layout.transit(origin, home), job, home, minutes);
    }

    /// Plate `plate`, finished at `origin`, is disposed of at the nearest chute. Whoever carries
    /// out the completion's dues closes the experiment after them (`advance_plan`).
    pub(super) fn dispose(&mut self, exp: ExpId, plate: u16, origin: NodeId) {
        self.left_in_place(origin, exp, &[plate]);
        let leg = |c: &NodeId| self.layout.transit(origin, *c);
        let chute = *self.layout.class(TRASH_TRAITS).iter().min_by(|a, b| leg(a).total_cmp(&leg(b))).expect("a lab with no trash is refused before it runs");
        let op = Operation { node: chute, from: chute, transit: 0.0, duration: 1.0, earliest_start: self.now, experiment: exp, measuring: false };
        let c = self.devices.peek(op);
        self.record.visit(exp, plate, chute, (c.arrival, c.idle, c.departure));
        self.record.trashed(exp, plate);
        self.free_slot(exp, plate);
    }

    /// Plate `plate` left its slot: an owed plate takes it at once, or it is free.
    pub(super) fn free_slot(&mut self, exp: ExpId, plate: u16) {
        let home = self.home(exp, plate);
        let Some(owed) = self.gate.release(&mut self.slots, home) else { return };
        let next = self.homes[&owed].iter().position(Option::is_none).expect("an owed experiment with every plate placed");
        self.place_plate(owed, next as u16, home);
    }

    /// `exp` is done when every plate is back or disposed of: it leaves, and its record closes.
    pub(super) fn finish_if_done(&mut self, exp: ExpId) {
        if !self.tracks.get(&exp).is_some_and(Track::settled) {
            return;
        }
        self.tracks.remove(&exp);
        self.homes.remove(&exp);
        self.gate.leave();
        let copy = self.cells.copy_of(exp);
        self.cells.leave(exp);
        self.session.on_leave(exp, self.now);
        let event = self.event_of(exp).into_owned();
        self.record.close(&event, copy);
    }

    /// A one-plate storage visit of `exp`'s plate `plate`, travelling from `from`.
    pub(super) fn storage_job(&self, exp: ExpId, plate: u16, visit: Visit, from: NodeId) -> Job {
        let step = if visit == Visit::Retrieve { 0 } else { self.exps.plan(exp).steps.len().saturating_sub(1) as u16 };
        Job { exp, step, visit, plate: Some(plate), plates: 1, time_sensitive: false, attempts: 0, from }
    }
}

/// The zone an experiment is kept in, if it names one.
fn zone(e: &crate::demand::DemandEvent) -> Option<&str> {
    e.dag.as_ref().and_then(|d| d.zone.as_deref())
}
