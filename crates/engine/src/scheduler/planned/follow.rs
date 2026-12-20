//! FOLLOWING a timetable with RIGHT-SHIFT repair (Abumaizar and Svestka 1997): each entry goes
//! where the plan routed it, experiments are admitted in the plan's order, and each instrument
//! serves its sequence, idle until the entry it serves next is there (`Session::wait`). The rule
//! keeps a timetable (`Session::timetable`), so on a failure the work stays with its instrument
//! to wait for the repair, and every later entry shifts right in the same order.
//!
//! Two details keep it from deadlocking:
//! - **Storage is not held to its sequence.** A plate hotel serves the waiting plate that comes
//!   first in its plan and never waits for one: held to its order it deadlocks against
//!   admission, which needs its room.
//! - **Unplanned entries** (a park the plan did not need) are served when nothing planned is
//!   waiting, so they never block a sequence.
//!
//! **Non-delay** (`Follow::nondelay`): no instrument waits at all. A free instrument with a plate
//! waiting serves what `Book::choose` picks: the entry its plan serves next, else an entry the
//! plan does not hold there, else the waiting one its sequence comes to first. Routing, admission
//! and the repair are unchanged.
//!
//! An entry that will never come no longer holds its instrument: one given up on after
//! `MAX_ATTEMPTS` failures, and any of an experiment that has left.
//!
//! **Re-planning** (`Follow::replanning`, `replan.rs`): at each failure the plan is REVISED
//! instead (`Session::replans`): the rest of the day is planned again from the run as it stands,
//! or the failed instrument's work is inserted again (insertion repair), and followed from there,
//! with what is behind and who was admitted kept (`Book::revise`).
//!
//! The plan's book, which decides all of the above, is `book.rs` (moved there unchanged).

use super::book::Book;
use super::record::key_of;
use crate::engine::core::{Entry, ExpId, NodeId, Snapshot};
use crate::engine::DayPlan;
use crate::planning::Timetable;
use super::replan::Replanner;
use crate::scheduler::{AdmitCtx, Init, PickCtx, RouteCtx, Served, Session};
use rand::RngCore;
use std::sync::Arc;

/// One run following a plan: the session the engine talks to; the plan's book does the work.
#[derive(Clone)]
pub(super) struct Follow {
    book: Book,
    /// What re-plans the rest of the day at a failure (`replan.rs`), if the plan is revised.
    replan: Option<Replanner>,
    /// The first plan's figures, and the re-plans so far (`Session::day_plan`).
    day: DayPlan,
}

impl Follow {
    pub fn new(plan: Arc<Timetable>, init: &Init) -> Self {
        Self { day: super::figures::day_plan(init, &plan), book: Book::new(plan, init), replan: None }
    }

    /// Follow `plan`, revising it with `replanner` at each failure.
    pub fn replanning(plan: Arc<Timetable>, init: &Init, replanner: Replanner) -> Self {
        let mut follow = Self::new(plan, init);
        follow.day.repair = replanner.repair().name().into();
        Self { replan: Some(replanner), ..follow }
    }

    /// Followed non-delay when `on`: no instrument idles while a plate waits in its queue.
    pub fn nondelay(mut self, on: bool) -> Self {
        self.book.nondelay = on;
        self
    }
}

impl Session for Follow {
    fn timetable(&self) -> bool {
        true
    }

    fn replans(&self) -> bool {
        self.replan.is_some()
    }

    fn on_replan(&mut self, now: Option<&Snapshot>) {
        if let Some(replanner) = &self.replan {
            let now = now.expect("a rule that re-plans needs a run it can copy: the in-process transport, not a fleet");
            let plan = replanner.revise(now, &self.book.plan);
            self.book.revise(Arc::new(plan));
            self.day.replans += 1;
        }
    }

    fn day_plan(&self) -> Option<DayPlan> {
        Some(self.day.clone())
    }

    fn wait(&self, ctx: &PickCtx) -> bool {
        self.book.waits(ctx)
    }

    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        self.book.choose(ctx)
    }

    fn route(&self, ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
        self.book.routed(ctx)
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        self.book.admits(ctx)
    }

    fn on_admit(&mut self, exp: ExpId, _now: f64) {
        self.book.admit(exp);
    }

    fn on_start(&mut self, entry: &Entry, _at: NodeId, _now: f64) {
        self.book.pass(key_of(entry));
    }

    fn on_withdraw(&mut self, entry: &Entry, _at: NodeId, _now: f64) {
        self.book.failed(entry, false);
    }

    fn on_complete(&mut self, served: &Served) {
        if !served.performed {
            self.book.failed(&served.entry, true);
        }
    }

    fn on_leave(&mut self, exp: ExpId, _now: f64) {
        self.book.leave(exp);
    }
}
