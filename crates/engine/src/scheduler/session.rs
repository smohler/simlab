//! The rebuilt rule interface (rebuild slice 5a, ENGINE_PLAN 2.1): a stateless POLICY
//! ([`Scheduler`]) that opens one [`Session`] per run, which holds every bit of the rule's
//! mutable state. One policy can serve every rayon thread, and no state leaks between runs.
//!
//! **Decisions take `&self`**, so a rule cannot change its state while deciding (audit P12):
//! every answer the engine asks for is executed, and the state moves only in the COMMIT hooks,
//! which report what happened. Preemption happens only between steps: a running step is never
//! interrupted, and a time slice is one step.
//!
//! - `route`: a step is ready; which instrument takes it (an id among `ctx.candidates`).
//!   Default: earliest start, the neutral routing every discipline-only rule states.
//! - `pick`: an instrument freed; whom it serves (an index into `ctx.waiting`). Default FIFO.
//! - `admit`: who enters storage next (an index into `ctx.backlog`). Default FIFO by
//!   submission. A committed pick that does not fit blocks the gate (`engine::core::gate`).
//! - `hold`: keep a plate in place for its next step on the same instrument (Q3). Default:
//!   only when that step is time-sensitive.
//! - `timetable`, `wait`, `replans`: opt-in hooks for a rule that follows a plan fixed before
//!   the run (instruments keep their work through a failure; an instrument may wait for the
//!   entry its plan serves next). All off by default.
//! - `carry`: on a lab with carriers, which of the waiting moves free units take first (an index
//!   into `ctx.moves`). Default: the oldest, the order the engine kept before a rule could choose.
//!
//! `on_route` is the commit of a routing: the rule hears where each job it routed was sent, so a
//! rule that spreads or gathers an experiment's plates knows where its siblings went before they
//! join a queue, without keeping state inside `route(&self)`.
//!
//! Reached as `scheduler::Scheduler`; `engine::run` drives the event core with it. (The older
//! trait, `LegacyRule`, and its adapter were deleted in slice 12 once every rule was native.)

use super::compose;
use super::context::{AdmitCtx, CarryCtx, HoldCtx, PickCtx, RouteCtx};
use super::inputs::{Input, Need};
use crate::demand::DemandEvent;
use crate::engine::core::{Entry, ExpId, ExpView, Job, NodeId, Snapshot};
use crate::graph::Graph;
use crate::parameters::Parameters;
use rand::RngCore;

/// What a session is opened with: the run's seed, the facility, its parameters and the week.
/// A rule reads what it needs from these (the seed, the plans through the views); the engine
/// hands it nothing else.
#[derive(Clone, Copy)]
pub struct Init<'a> {
    pub seed: u64,
    pub graph: &'a Graph,
    pub params: &'a Parameters,
    pub events: &'a [DemandEvent],
    /// The simulated minute the session opens at (0 for a run's first policy, the commit instant for a switched-in one, a
    /// snapshot's instant for one it continues under, `Snapshot::resume_under`, which also says what it is told).
    pub now: f64,
}

/// A service that ended, with its REAL minutes (`end - start`). `performed` is false for a
/// refused or abandoned service.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Served {
    pub entry: Entry,
    pub node: NodeId,
    pub start: f64,
    pub end: f64,
    pub minutes: f64,
    pub performed: bool,
}

/// A rule: stateless and shareable.
pub trait Scheduler: Send + Sync {
    fn name(&self) -> &'static str;

    /// The external inputs this rule ranks on (E1), as `scheduler::inputs::reads` states them.
    fn needs(&self) -> &'static [(Input, Need)] {
        &[]
    }

    /// The rule's state for one run.
    fn session(&self, init: &Init) -> Box<dyn Session>;
}

/// A copy of a session, for a snapshot of its run (`engine::core::snapshot`, issue #79): a
/// snapshot continued under the same rule carries on with a copy of the rule's state at that
/// instant, so it decides exactly as the run itself goes on to. Implemented for every `Clone`
/// session, so a rule's only duty is to derive `Clone` on its session; one that cannot does not
/// compile, rather than refusing a snapshot at run time.
pub trait Fork {
    fn fork(&self) -> Box<dyn Session>;
}

impl<T: Session + Clone + 'static> Fork for T {
    fn fork(&self) -> Box<dyn Session> {
        Box::new(self.clone())
    }
}

/// A session that wraps another (`Switching`'s, a test's) derives `Clone` through this.
impl Clone for Box<dyn Session> {
    fn clone(&self) -> Self {
        self.fork()
    }
}

/// One run of a rule. Decisions (`&self`) are always executed; commits (`&mut self`) report only
/// what happened. `rng` is the run's SCHED-salted stream (`scheduler::rng`). Every session is
/// `Clone` ([`Fork`]), so a run can be snapshot and continued.
pub trait Session: Fork {
    fn route(&self, ctx: &RouteCtx, _rng: &mut dyn RngCore) -> NodeId {
        compose::earliest_start(ctx)
    }

    fn pick(&self, ctx: &PickCtx, _rng: &mut dyn RngCore) -> usize {
        compose::fifo(ctx)
    }

    fn admit(&self, ctx: &AdmitCtx, _rng: &mut dyn RngCore) -> usize {
        compose::fifo_submit(ctx)
    }

    fn hold(&self, ctx: &HoldCtx) -> bool {
        ctx.next_time_sensitive
    }

    /// Does this rule keep instruments to a TIMETABLE fixed before the run? Then routing may name
    /// an instrument that is down (the work waits there for its repair), a failure leaves the
    /// failed entry and the queue at their instrument instead of routing them again (unless the
    /// rule `replans`), a repair does not re-offer work, and a free instrument may stay idle for
    /// the entry its plan serves next (`wait`). Off by default: a rule that decides as it goes.
    fn timetable(&self) -> bool {
        false
    }

    /// A timetable's instrument is free with `ctx.waiting` it may start: stay idle until an entry
    /// not yet here arrives? A join or a finish there asks again. Asked only when `timetable`.
    fn wait(&self, _ctx: &PickCtx) -> bool {
        false
    }

    /// A timetable REVISED at each failure: the failed entry and the queue at the failed
    /// instrument are routed again, as for a rule that decides as it goes, each after
    /// `on_withdraw` has told the rule it left; before any of it is routed, `on_replan` hands the
    /// rule the run as it stands, so it revises its plan first. Read only when `timetable`.
    fn replans(&self) -> bool {
        false
    }

    /// A failure under a rule that `replans`: `now` is a snapshot of the run at the failure,
    /// with the work it moved not yet routed again (`Snapshot::problem` reads the rest of the
    /// day from it; `Snapshot::resume_under` continues it under any rule), or `None` on a
    /// transport that cannot be copied (a fleet's). Heard once per instant with a failure, before
    /// that work is routed.
    fn on_replan(&mut self, _now: Option<&Snapshot>) {}

    /// A rule that follows a plan of the day: the plan's own figures and its re-plans so far,
    /// read once at the end of the run (`Results::plan`). `None` for a rule that decides as it goes.
    fn day_plan(&self) -> Option<crate::engine::DayPlan> {
        None
    }

    /// Which waiting move free carriers take first (`CarryCtx`, only on a lab with `[[carrier]]`
    /// and only when two or more are takeable): an index into `ctx.moves`. The oldest by default.
    fn carry(&self, _ctx: &CarryCtx) -> usize {
        0
    }

    /// May the gate admit with `in_system` admitted and unfinished? The policy-switch barrier.
    fn may_admit(&self, _in_system: usize) -> bool {
        true
    }

    /// Arrived (joined the backlog).
    fn on_join(&mut self, _exp: &ExpView, _now: f64) {}

    fn on_admit(&mut self, _exp: ExpId, _now: f64) {}

    /// `job` was routed to `to` at `now` and is on its way: after every executed `route`, a
    /// re-route after a failure included, and after each plate's storage placement at admission
    /// (`job.visit` is `Retrieve` there). It joins `to`'s queue later (`on_enqueue`), after its
    /// transit and, with carriers, its wait for one. A workcell copy's choice asks `route` for a
    /// probe it does not send, so it commits nothing here.
    fn on_route(&mut self, _job: &Job, _to: NodeId, _now: f64) {}

    fn on_enqueue(&mut self, _entry: &Entry, _at: NodeId, _exp: &ExpView) {}

    fn on_start(&mut self, _entry: &Entry, _at: NodeId, _now: f64) {}

    fn on_complete(&mut self, _served: &Served) {}

    /// `entry` left `at`'s queue UNSERVED, to be routed elsewhere: its instrument failed at the
    /// door, or a failure there moved the queue. It was not started, so `on_start` and
    /// `on_complete` never name it; a rule that counts what is queued (the fair-share rules) drops
    /// it here. A new `on_enqueue` follows when the new instrument takes it.
    fn on_withdraw(&mut self, _entry: &Entry, _at: NodeId, _now: f64) {}

    /// Finished: every plate returned or disposed of.
    fn on_leave(&mut self, _exp: ExpId, _now: f64) {}

    fn next_timer(&self) -> Option<f64> {
        None
    }

    fn on_timer(&mut self, _now: f64) {}
}
