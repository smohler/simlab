//! The session of a [`Switching`](super::Switching) run (S-157, rebuild slice 5b): it delegates
//! every decision and commit to the CURRENT policy's session, and is where a requested swap
//! commits (the drain barrier). Split from `switching.rs`, which keeps the policy, the request
//! path and the watcher; see its header for why the answer is drain.

use super::super::context::{AdmitCtx, CarryCtx, HoldCtx, PickCtx, RouteCtx};
use super::super::session::{Init, Served, Session};
use super::Shared;
use crate::demand::DemandEvent;
use crate::engine::core::{Entry, ExpId, ExpView, Job, NodeId};
use crate::graph::Graph;
use crate::parameters::Parameters;
use rand::RngCore;
use std::cell::RefCell;
use std::sync::Arc;

/// The run's `Init`, owned, so an incoming policy can open its session mid-run.
#[derive(Clone)]
pub(super) struct Run {
    pub seed: u64,
    pub graph: Graph,
    pub params: Parameters,
    pub events: Vec<DemandEvent>,
}

/// One run under a switchable policy.
pub(super) struct Live {
    shared: Arc<Shared>,
    current: RefCell<Box<dyn Session>>,
    run: Run,
    /// Arrived and not admitted, with when each arrived: replayed to an incoming policy.
    backlog: Vec<(ExpView, f64)>,
    in_system: usize,
    /// The latest instant a hook was told: when a swap commits at the barrier, the incoming session opens then.
    seen: std::cell::Cell<f64>,
    /// A copy for a snapshot of the run (`Session::fork`): it follows the policy in force at the
    /// instant and never commits a requested swap, which belongs to the live run the watcher
    /// serves (a copy that committed it would take it from that run).
    detached: bool,
}

impl Clone for Live {
    fn clone(&self) -> Self {
        let (current, run, backlog) = (self.current.clone(), self.run.clone(), self.backlog.clone());
        Self { shared: Arc::clone(&self.shared), current, run, backlog, in_system: self.in_system, seen: self.seen.clone(), detached: true }
    }
}

impl Live {
    pub fn new(shared: Arc<Shared>, current: RefCell<Box<dyn Session>>, run: Run) -> Self {
        Self { shared, current, run, backlog: Vec::new(), in_system: 0, seen: std::cell::Cell::new(0.0), detached: false }
    }

    /// Swap in the pending policy, if any. Caller has established that the system is empty.
    fn commit(&self) {
        let Some(incoming) = self.shared.commit() else { return };
        let now = self.seen.get();
        let init = Init { seed: self.run.seed, graph: &self.run.graph, params: &self.run.params, events: &self.run.events, now };
        let mut session = incoming.policy.session(&init);
        self.backlog.iter().for_each(|(exp, at)| session.on_join(exp, *at));
        *self.current.borrow_mut() = session;
    }

    /// Advance the latest instant a hook was told; it never moves back.
    fn ratchet(&self, now: f64) {
        self.seen.set(self.seen.get().max(now));
    }

    fn waiting(&self) -> bool {
        !self.detached && self.shared.pending.lock().expect("the pending policy").is_some()
    }
}

impl Session for Live {
    fn route(&self, ctx: &RouteCtx, rng: &mut dyn RngCore) -> NodeId {
        self.current.borrow().route(ctx, rng)
    }

    fn pick(&self, ctx: &PickCtx, rng: &mut dyn RngCore) -> usize {
        self.current.borrow().pick(ctx, rng)
    }

    fn admit(&self, ctx: &AdmitCtx, rng: &mut dyn RngCore) -> usize {
        self.current.borrow().admit(ctx, rng)
    }

    fn hold(&self, ctx: &HoldCtx) -> bool {
        self.current.borrow().hold(ctx)
    }

    fn timetable(&self) -> bool {
        self.current.borrow().timetable()
    }

    fn wait(&self, ctx: &PickCtx) -> bool {
        self.current.borrow().wait(ctx)
    }

    fn replans(&self) -> bool {
        self.current.borrow().replans()
    }

    fn on_replan(&mut self, now: Option<&crate::engine::core::Snapshot>) {
        self.current.borrow_mut().on_replan(now);
    }

    fn day_plan(&self) -> Option<crate::engine::DayPlan> {
        self.current.borrow().day_plan()
    }

    fn carry(&self, ctx: &CarryCtx) -> usize {
        self.current.borrow().carry(ctx)
    }

    /// The barrier, and where a drained swap commits.
    fn may_admit(&self, in_system: usize) -> bool {
        if self.waiting() {
            if in_system > 0 {
                return false;
            }
            self.commit();
        }
        self.current.borrow().may_admit(in_system)
    }

    fn on_join(&mut self, exp: &ExpView, now: f64) {
        self.ratchet(now);
        self.backlog.push((exp.clone(), now));
        self.current.get_mut().on_join(exp, now);
    }

    fn on_admit(&mut self, exp: ExpId, now: f64) {
        self.ratchet(now);
        self.backlog.retain(|(e, _)| e.id != exp);
        self.in_system += 1;
        self.current.get_mut().on_admit(exp, now);
    }

    fn on_route(&mut self, job: &Job, to: NodeId, now: f64) {
        self.ratchet(now);
        self.current.get_mut().on_route(job, to, now);
    }

    fn on_enqueue(&mut self, entry: &Entry, at: NodeId, exp: &ExpView) {
        self.current.get_mut().on_enqueue(entry, at, exp);
    }

    fn on_start(&mut self, entry: &Entry, at: NodeId, now: f64) {
        self.ratchet(now);
        self.current.get_mut().on_start(entry, at, now);
    }

    fn on_complete(&mut self, served: &Served) {
        self.ratchet(served.end);
        self.current.get_mut().on_complete(served);
    }

    fn on_withdraw(&mut self, entry: &Entry, at: NodeId, now: f64) {
        self.current.get_mut().on_withdraw(entry, at, now);
    }

    /// The last experiment of the outgoing policy left: a pending swap commits now.
    fn on_leave(&mut self, exp: ExpId, now: f64) {
        self.ratchet(now);
        self.current.get_mut().on_leave(exp, now);
        self.in_system -= 1;
        if self.in_system == 0 {
            self.commit();
        }
    }

    fn next_timer(&self) -> Option<f64> {
        self.current.borrow().next_timer()
    }

    fn on_timer(&mut self, now: f64) {
        self.ratchet(now);
        self.current.get_mut().on_timer(now);
    }
}
