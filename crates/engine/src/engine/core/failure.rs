//! Failures and refusals enter the same queues (rebuild slice 5a2, ENGINE_PLAN 1.6).
//!
//! **The draw.** At dispatch of a PROCESSING step (`Visit::Process`: one draw per service, per
//! plate on a Single class and once per batch on a Multi one; retrieval, parks, measurement and
//! returns never draw, the old walk's S-61 rule kept), after the rule's pick and before
//! `on_start`, the core asks
//! `Devices::fails(node, fail_rate, rng)` with the EXPERIMENT's own failure stream
//! (`experiment_seed(seed, id) ^ FAIL_SEED_SALT`), so failure draws share no stream with the
//! rule's decisions or the workload. Under `cloud` the device draws, and says so by REFUSING the
//! task; the refusal is answered at its own instant exactly like a drawn failure.
//!
//! **The response.** The instrument is booked down for `downtime` through the port and comes back
//! with an `Up` event. A `Failure` is recorded against the experiment whose service failed. That
//! entry (`attempts + 1`), and every entry waiting there (not an attempt of its own), go back
//! through the rule's ROUTING from the failed instrument (transit charged from it); a down instrument is never a candidate
//! while another of its class is up. When none is up, the rule picks among the down ones and the
//! entry waits in that queue for the repair (`routing.rs` `arrive_at`); when ANY instrument of
//! the class comes back, everything waiting at a still-down one is offered to the rule again
//! (`repaired`), so it never waits for a later repair than the first. A pinned entry (Retrieve,
//! Park or Return, at the plate's own storage node) is not moved: it waits in that queue for the
//! repair, back at its own `EntryId` place. `on_start` never fired for a drawn failure, so the
//! rule's state never saw the refused pick; a cloud refusal arrives after `on_start` and is
//! reported to the rule as `on_complete` with `performed: false` and 0 minutes.
//!
//! **Under a timetable** (`Session::timetable`, a plan fixed before the run) the work keeps its
//! instrument: the failed entry rejoins its queue there (`attempts + 1`, at its own `EntryId`
//! place, as a pinned one does), the queue stays, and a repair re-offers nothing. A timetable that
//! `replans` has its work routed again as above, each entry after `on_withdraw`, but first the
//! rule RE-PLANS: the moved work comes back to the failed instrument's door at once (a join there)
//! after a `Kind::Replan`, at which the rule is handed a snapshot of the run with that work still
//! unrouted (`snapshot::replan`); the joins then route it again by the new plan.
//!
//! **The bound.** An entry that meets its `MAX_ATTEMPTS`-th failure is given up on: the warning
//! the old walk printed is printed, no visit is recorded, and its plan moves on as if done, so the
//! run still ends. It is said out loud because the alternative is work silently not done.

use super::entry::{Entry, ExpId, NodeId};
use super::events::Kind;
use super::state::Core;
use crate::engine::experiment_seed;
use crate::paths::Failure;
use crate::scheduler::Served;
use rand::SeedableRng;
use rand::rngs::StdRng;

/// The most failures one entry meets before it is given up on (the old walk's bound, S-130).
pub const MAX_ATTEMPTS: u8 = 8;

/// "FAIL". Owned by the failure draws and no other stream.
pub const FAIL_SEED_SALT: u64 = 0x46_41_49_4C;

impl Core<'_> {
    /// Does `node` fail on this service? Drawn from `exp`'s own failure stream.
    pub(super) fn fails(&mut self, node: NodeId, exp: ExpId) -> bool {
        let seed = self.seed;
        let rng = self.fail_rngs.entry(exp).or_insert_with(|| StdRng::seed_from_u64(experiment_seed(seed, exp) ^ FAIL_SEED_SALT));
        let rate = self.graph.nodes[node].ops.step_fail_rate(self.params.fail_rate);
        self.devices.fails(node, rate, rng)
    }

    /// `node` failed `entry` at `t`: down for `downtime`, and its work goes elsewhere.
    pub(super) fn failed(&mut self, node: NodeId, entry: Entry, t: f64) {
        let until = t + self.repair_minutes(node);
        self.devices.mark_down(node, t, until);
        self.servers.list[node].down(until);
        self.events.push(until, Kind::Up(node));
        self.record.failure(entry.exp, Failure { node, time: t, end: until, latency: None });
        self.retry(entry, node);
        self.move_waiting(node);
    }

    /// The work waiting at `node`, which just went down, is routed again; under a timetable that
    /// is not revised (`Session::timetable`, not `replans`) it stays to wait for the repair.
    pub(super) fn move_waiting(&mut self, node: NodeId) {
        if self.keeps_work() {
            return;
        }
        let waiting = self.servers.list[node].drain_movable();
        waiting.into_iter().for_each(|e| self.reoffer(e, node));
    }

    /// Does a failure leave its work at its instrument (a timetable that is not revised)? Then a
    /// join at a down instrument waits there and a repair re-offers nothing (`routing.rs`).
    pub(super) fn keeps_work(&self) -> bool {
        self.session.timetable() && !self.session.replans()
    }

    /// `entry`, waiting at `from`, is moved by a failure there: routed again from where it
    /// waits. Not an attempt of its own: only a failure of ITS service counts toward `MAX_ATTEMPTS`, so a long queue drained by failures of others' services is
    /// never given up on (found at rebuild slice 5b: the profile fixture abandoned 563 visits).
    pub(super) fn reoffer(&mut self, entry: Entry, from: NodeId) {
        self.record.rerouted(entry.exp);
        self.session.on_withdraw(&entry, from, self.now);
        self.since.moved(&entry);
        self.reroute(entry.job(), from);
    }

    /// `job`, moved off `from` by a failure there, is routed again from it. Under a timetable that
    /// `replans` it first comes back to `from`'s door at once (a join there, which routes it again
    /// while another instrument of its class is up, `routing.rs`), after a [`Kind::Replan`]: the
    /// rule re-plans with the moved work still unrouted, then routes it by the new plan.
    fn reroute(&mut self, job: super::entry::Job, from: NodeId) {
        if !(self.session.timetable() && self.session.replans()) {
            return self.route_and_travel(job, &[from]);
        }
        if !self.events.kinds().any(|k| *k == Kind::Replan) {
            self.events.push(self.now, Kind::Replan);
        }
        let minutes = self.minutes_for(job, from);
        self.servers.list[from].expect(minutes, job.plates);
        self.events.push(self.now, Kind::Join { job, node: from, minutes });
    }

    /// `node` is repaired. Work `node` may serve that waits at a STILL-DOWN instrument of its class (it was routed
    /// there while the whole class was down) is offered to the rule again now, from where it
    /// waits, so it need not wait for a later repair than the one that just came (decided at
    /// rebuild slice 5b). Pinned work (at the plate's own storage node) stays. Two repairs at one
    /// instant apply in event order: work at the second, still down when the first comes back,
    /// is offered then, while work already queued at the first stays there.
    pub(super) fn repaired(&mut self, node: NodeId) {
        self.servers.list[node].up();
        self.servers.touch(node);
        self.carry_freed(node);
        if self.keeps_work() {
            return; // a timetable's work waits for its own instrument
        }
        let class = self.graph.nodes[node].traits;
        let down: Vec<NodeId> = self.layout.class(class).iter().copied().filter(|&n| self.servers.list[n].is_down()).collect();
        for n in down {
            let wanted: Vec<_> = self.servers.list[n].queue.iter().filter(|e| self.serves(node, e.job())).map(|e| e.id).collect();
            let waiting = self.servers.list[n].drain_where(|e| wanted.contains(&e.id));
            waiting.into_iter().for_each(|e| self.offer_again(e, n));
        }
    }

    /// `entry`, waiting at the still-down `from`, is offered to the rule again at a repair:
    /// routed at once, a re-planning rule included (a repair is not a failure: nothing re-plans).
    fn offer_again(&mut self, entry: Entry, from: NodeId) {
        self.record.rerouted(entry.exp);
        self.session.on_withdraw(&entry, from, self.now);
        self.since.moved(&entry);
        self.route_and_travel(entry.job(), &[from]);
    }

    /// A cloud device refused the service started at `start` on `node`; answered now.
    pub(super) fn refused(&mut self, node: NodeId, start: f64) {
        let entry = self.servers.list[node].finish().unwrap_or_else(|| panic!("a refusal at node {node}, which serves nothing"));
        let now = self.now;
        self.session.on_complete(&Served { entry, node, start, end: now, minutes: 0.0, performed: false });
        self.failed(node, entry, now);
        self.unride(node, start);
    }

    /// `entry` met a failure at `node`: routed again, or waiting there if pinned, or given up on.
    fn retry(&mut self, entry: Entry, node: NodeId) {
        if entry.attempts.saturating_add(1) >= MAX_ATTEMPTS {
            return self.abandon(entry, node);
        }
        self.record.rerouted(entry.exp);
        if entry.pinned() || self.keeps_work() {
            let back = Entry { attempts: entry.attempts + 1, ..entry };
            self.servers.list[node].join(back);
            return self.servers.touch(node);
        }
        self.since.moved(&entry);
        self.reroute(entry.retry(node), node);
    }

    fn abandon(&mut self, entry: Entry, node: NodeId) {
        eprintln!(
            "Warning: experiment {}'s operation was refused by {MAX_ATTEMPTS} instruments in a row; it was NOT \
             performed, and no visit is recorded for it",
            entry.exp
        );
        if entry.pinned() {
            // A pinned refusal rejoined its queue each time, so it is still counted there; a
            // drawn failure never reaches a pinned entry (only a processing step draws), so this
            // is the one report of its leaving.
            self.session.on_withdraw(&entry, node, self.now);
        }
        self.abandoned += usize::from(entry.plates);
        if entry.visit == super::entry::Visit::Process {
            self.step_performed(entry.exp, entry.step, entry.plates, false);
        }
        self.windows.started(&entry, self.now);
        self.windows.steps.dropped(&(entry.exp, entry.step, entry.plate), entry.plates.into(), false);
        self.advance_plan(entry, node, self.now);
    }
}
