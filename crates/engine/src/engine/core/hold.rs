//! What a completion makes due, and Q3: consecutive steps on one instrument (rebuild slice 5a2,
//! ENGINE_PLAN 1.4).
//!
//! A released step's plates go on: a Multi step's group as ONE job, a Single step's plates one
//! job each, every one routed on its own. Each plate's wait for its siblings is recorded first
//! (its sync wait, Q8).
//!
//! **Q3.** When every plate of the job has just been served a step at instrument X, and this step
//! is one X may serve:
//! 1. **Hold.** If X is idle and the rule holds (`Session::hold`; by default only when this step
//!    is time-sensitive, i.e. declares `max_wait`), X is not released: the step starts there at
//!    once, with no queue and no other entry in between.
//! 2. **Park.** Otherwise the step is routed as any other. If the rule picks X again and someone
//!    is waiting at X, the plates PARK: each travels X -> its own storage node, the storage robot
//!    serves a Park entry there (the plate's return minutes), and once every plate of the job is
//!    done it travels back and joins X's queue. X serves the others meanwhile. No slot is taken:
//!    the plate already holds one.
//! 3. **Continue.** If the rule picks X and nobody waits there, the job joins X at once, with no
//!    transit and no storage pass nobody would benefit from.
//!
//! **With carriers** (`carry`) the plates are inside X until carried off, and X has no room to keep
//! them while it serves another: picked again, they start at once if X is idle, and otherwise park.

use super::entry::{ExpId, Job, NodeId, Visit};
use super::progress::{Arrived, Next, Ready};
use super::state::{Core, Parked};
use crate::graph::NodeCapacity;
use crate::scheduler::HoldCtx;

impl Core<'_> {
    /// Carry out what a completion made due for `exp`.
    pub(super) fn follow(&mut self, exp: ExpId, next: Vec<Next>) {
        for n in next {
            match n {
                Next::Step(ready) => self.release(exp, ready),
                Next::Return { plate, origin, .. } => self.go_home(exp, plate, origin),
                Next::Trash { plate, origin, .. } => self.dispose(exp, plate, origin),
                Next::Wait { step, until } => self.wait_for_release(exp, step, until),
            }
        }
    }

    /// A released step: its sync waits, then its job or jobs. With carriers, a step one of whose
    /// plates is on its way home to wait for it waits for that plate (`carry/held.rs`).
    pub(super) fn release(&mut self, exp: ExpId, ready: Ready) {
        if self.defer_if_stowing(exp, &ready) {
            return;
        }
        ready.sync_waits().into_iter().for_each(|(p, w)| self.record.sync(exp, p, w));
        ready.planned_waits().into_iter().for_each(|(p, w)| self.record.planned(exp, p, w));
        let plan = self.exps.plan(exp);
        let step = &plan.steps[ready.step as usize];
        let visit = if is_measure(&plan, ready.step) { Visit::Measure } else { Visit::Process };
        let job = |plate, plates| Job { exp, step: ready.step, visit, plate, plates, time_sensitive: step.max_wait.is_some(), attempts: 0, from: 0 };
        if step.max_wait.is_some() {
            self.released.insert((exp, ready.step), ready.at);
        }
        if step.class.capacity == NodeCapacity::MultiSample {
            return self.go_on(job(None, ready.plates.len() as u16), &ready.plates);
        }
        ready.plates.iter().for_each(|a| self.go_on(job(Some(a.plate), 1), std::slice::from_ref(a)));
    }

    /// Q3, then routing; a job already past its expiry is skipped instead (`window/expiry.rs`).
    fn go_on(&mut self, job: Job, plates: &[Arrived]) {
        if !self.watch(Job { from: plates[0].origin, ..job }, self.now) {
            return;
        }
        let here = self.in_place(job, plates);
        if let Some(x) = here.filter(|&x| self.holds(job, x)) {
            return self.continue_at(Job { from: x, ..job }, x);
        }
        let origins: Vec<NodeId> = plates.iter().map(|a| a.origin).collect();
        let node = self.route(Job { from: origins[0], ..job }, &origins);
        match here {
            Some(x) if x == node && !self.servers.list[x].queue.is_empty() => self.park(job, x, plates),
            // With carriers there is no room to keep the plates inside X while it serves another.
            Some(x) if x == node && self.carry.on && !self.servers.list[x].is_idle() => self.park(job, x, plates),
            Some(x) if x == node && self.carry.on => self.continue_at(Job { from: x, ..job }, x),
            // With carriers, one unit fetches the group from wherever its plates stand (`carry`).
            _ if self.carry.on && origins.iter().any(|&o| o != node) => self.carry_off(job, plates, node),
            _ => self.travel(job, &origins, node),
        }
    }

    /// X, when every plate of `job` was just served a step at X and X serves `job`'s class.
    fn in_place(&self, job: Job, plates: &[Arrived]) -> Option<NodeId> {
        let x = plates.first()?.origin;
        let track = &self.tracks[&job.exp];
        let all_here = plates.iter().all(|a| a.origin == x && track.stepped(a.plate));
        (all_here && self.serves(x, job)).then_some(x)
    }

    /// X is idle and the rule keeps the plate there.
    fn holds(&self, job: Job, x: NodeId) -> bool {
        let server = &self.servers.list[x];
        let ctx = HoldCtx { now: self.now, node: x, next_time_sensitive: job.time_sensitive, others_waiting: server.queue.len() as u32 };
        server.is_idle() && (self.graph.nodes[x].ops.load == 0.0 || self.operator_ready()) && self.session.hold(&ctx)
    }

    /// The step starts at X now: it joins and is served at once, ahead of anyone waiting.
    fn continue_at(&mut self, job: Job, x: NodeId) {
        let plates = self.plates_of_job(job);
        self.left_in_place(x, job.exp, &plates);
        let minutes = self.minutes_for(job, x);
        let id = self.enter(job, x, minutes);
        let index = self.servers.list[x].queue.iter().position(|e| e.id == id).expect("the entry just joined");
        let entry = self.servers.list[x].take(index);
        self.serve(x, entry);
    }

    /// `job`, whose plates stand at X, passes through storage before joining X: X can neither
    /// start it now nor keep it waiting (`Core::send`, with carriers).
    pub(super) fn park_job(&mut self, job: Job, x: NodeId) {
        let plates: Vec<Arrived> = self.plates_of_job(job).into_iter().map(|plate| Arrived { plate, origin: x, free_since: self.now }).collect();
        self.park(job, x, &plates);
    }

    /// Every plate of `job` passes from where it stands through its own storage node before
    /// joining X again.
    fn park(&mut self, job: Job, x: NodeId, plates: &[Arrived]) {
        self.parked.insert((job.exp, job.step, job.plate), Parked { job, node: x, left: plates.len(), latest: self.now });
        for a in plates {
            let home = self.home(job.exp, a.plate);
            let park = Job { visit: Visit::Park, plate: Some(a.plate), plates: 1, time_sensitive: false, attempts: 0, from: a.origin, ..job };
            let minutes = self.minutes_for(park, home);
            self.send(self.now + self.layout.transit(a.origin, home), park, home, minutes);
        }
    }

    /// A park finished at `home` at `t`: when the job's last one is done, it travels back to X.
    pub(super) fn unparked(&mut self, park: Job, home: NodeId, t: f64) {
        if self.carry.on && self.carry_stowed(park.exp, park.plate.expect("a park carries one plate"), home) {
            return;
        }
        if self.stow_done(park, home, t) {
            return;
        }
        let key = [park.plate, None].map(|plate| (park.exp, park.step, plate)).into_iter().find(|k| self.parked.contains_key(k));
        let key = key.expect("a park nobody is waiting on");
        let p = self.parked.get_mut(&key).expect("found above");
        (p.left, p.latest) = (p.left - 1, p.latest.max(t + self.layout.transit(home, p.node)));
        if p.left > 0 {
            return;
        }
        let Parked { job, node, latest, .. } = self.parked.remove(&key).expect("found above");
        let minutes = self.minutes_for(job, node);
        self.send(latest, Job { from: home, ..job }, node, minutes);
    }
}

/// The plan's measurement: its last step, when it measures any plate (`Plan::from_dag`'s layout).
pub(super) fn is_measure(plan: &crate::paths::plan::Plan, step: u16) -> bool {
    step as usize + 1 == plan.steps.len() && plan.plates.iter().any(|p| p.measured)
}
