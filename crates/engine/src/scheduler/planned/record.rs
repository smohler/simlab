//! The RECORDER: any rule, run as itself, with the timetable its run produced written down
//! (`planning::Timetable`): each instrument's entries in the order it started them (`on_start`,
//! with the start as the planned one), which also says where each was routed, and the order of
//! admission (`on_admit`). "Plan the day with rule X" is a run of X with no failures
//! ([`plan_day`]). Every decision is the wrapped rule's own; the recorder only listens.

use super::super::context::{AdmitCtx, CarryCtx, HoldCtx, PickCtx, RouteCtx};
use super::super::session::{Init, Scheduler, Served, Session};
use super::super::inputs::{Input, Need};
use crate::engine::core::{Entry, ExpId, ExpView, Job, NodeId};
use crate::planning::{Key, Timetable};
use rand::RngCore;
use std::sync::{Arc, Mutex};

/// The key a timetable files `entry` under.
pub fn key_of(entry: &Entry) -> Key {
    Key { exp: entry.exp, step: entry.step, visit: entry.visit, plate: entry.plate }
}

/// `rule`, recording the timetable of each run it makes (the last run's is kept).
pub struct Recorder<'a> {
    rule: &'a dyn Scheduler,
    out: Arc<Mutex<Timetable>>,
}

impl<'a> Recorder<'a> {
    pub fn new(rule: &'a dyn Scheduler) -> Self {
        Self { rule, out: Arc::new(Mutex::new(Timetable::new(rule.name()))) }
    }

    /// The timetable recorded so far.
    pub fn timetable(&self) -> Timetable {
        self.out.lock().expect("the recorded timetable").clone()
    }
}

impl Scheduler for Recorder<'_> {
    fn name(&self) -> &'static str {
        self.rule.name()
    }

    fn needs(&self) -> &'static [(Input, Need)] {
        self.rule.needs()
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        *self.out.lock().expect("the recorded timetable") = Timetable::new(self.rule.name());
        Box::new(Recording { inner: self.rule.session(init), out: self.out.clone() })
    }
}

/// One recorded run: the rule's own session, and the timetable it is writing.
struct Recording {
    inner: Box<dyn Session>,
    out: Arc<Mutex<Timetable>>,
}

/// A copy for a snapshot of the run (`Session::fork`) writes into a timetable of its OWN, a copy
/// of the one recorded so far: a continuation never writes into the run's recording, which the
/// run goes on writing unaffected. To read a continuation's timetable, continue the snapshot
/// under a `Recorder` of its rule (`Snapshot::resume_under`).
impl Clone for Recording {
    fn clone(&self) -> Self {
        let so_far = self.out.lock().expect("the recorded timetable").clone();
        Self { inner: self.inner.clone(), out: Arc::new(Mutex::new(so_far)) }
    }
}

impl Recording {
    fn write(&self, f: impl FnOnce(&mut Timetable)) {
        f(&mut self.out.lock().expect("the recorded timetable"));
    }
}

impl Session for Recording {
    fn route(&self, ctx: &RouteCtx, rng: &mut dyn RngCore) -> NodeId {
        self.inner.route(ctx, rng)
    }

    fn pick(&self, ctx: &PickCtx, rng: &mut dyn RngCore) -> usize {
        self.inner.pick(ctx, rng)
    }

    fn admit(&self, ctx: &AdmitCtx, rng: &mut dyn RngCore) -> usize {
        self.inner.admit(ctx, rng)
    }

    fn hold(&self, ctx: &HoldCtx) -> bool {
        self.inner.hold(ctx)
    }

    fn timetable(&self) -> bool {
        self.inner.timetable()
    }

    fn wait(&self, ctx: &PickCtx) -> bool {
        self.inner.wait(ctx)
    }

    fn replans(&self) -> bool {
        self.inner.replans()
    }

    fn on_replan(&mut self, now: Option<&crate::engine::core::Snapshot>) {
        self.inner.on_replan(now);
    }

    fn day_plan(&self) -> Option<crate::engine::DayPlan> {
        self.inner.day_plan()
    }

    fn carry(&self, ctx: &CarryCtx) -> usize {
        self.inner.carry(ctx)
    }

    fn may_admit(&self, in_system: usize) -> bool {
        self.inner.may_admit(in_system)
    }

    fn on_join(&mut self, exp: &ExpView, now: f64) {
        self.inner.on_join(exp, now);
    }

    fn on_admit(&mut self, exp: ExpId, now: f64) {
        self.write(|t| t.admit(exp));
        self.inner.on_admit(exp, now);
    }

    fn on_route(&mut self, job: &Job, to: NodeId, now: f64) {
        self.inner.on_route(job, to, now);
    }

    fn on_enqueue(&mut self, entry: &Entry, at: NodeId, exp: &ExpView) {
        self.inner.on_enqueue(entry, at, exp);
    }

    fn on_start(&mut self, entry: &Entry, at: NodeId, now: f64) {
        self.write(|t| t.push(at, key_of(entry), Some(now)));
        self.inner.on_start(entry, at, now);
    }

    fn on_complete(&mut self, served: &Served) {
        self.inner.on_complete(served);
    }

    fn on_withdraw(&mut self, entry: &Entry, at: NodeId, now: f64) {
        self.inner.on_withdraw(entry, at, now);
    }

    fn on_leave(&mut self, exp: ExpId, now: f64) {
        self.inner.on_leave(exp, now);
    }

    fn next_timer(&self) -> Option<f64> {
        self.inner.next_timer()
    }

    fn on_timer(&mut self, now: f64) {
        self.inner.on_timer(now);
    }
}
