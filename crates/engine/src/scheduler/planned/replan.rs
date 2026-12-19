//! RE-PLANNING at each failure, with the SIMULATION planner.
//!
//! [`Replanned`] (`replanned:<rule>`, e.g. `replanned:srtf`) plans the day with the rule as
//! `planned:<rule>` does, and follows it; but at each failure, instead of shifting the rest right,
//! it plans the rest of the day again from the run as it stands (`Session::on_replan`) and follows
//! the new plan. The planner is [`Simulation`]: continue a snapshot of the run under the rule,
//! with failures off from the instant, and record the timetable it produces. A simulated day costs
//! milliseconds (a week of thousands of experiments, about half a second), and that cost is paid
//! at every failure. Everything is drawn from the run's own seed, so one seed gives one day,
//! every re-plan included. `replanned:cpsat` re-plans with CP-SAT instead (`planner.rs`), from the
//! plan it replaces, within `Parameters::plan_budget` each time.

use super::planner::{ByRule, DayPlanner};
use super::{intern, Follow, Recorder};
use crate::engine::core::{Continue, Snapshot};
use crate::inputs::{Input, Need, REPLANNED};
use crate::planning::{Budget, Planner, Problem, Timetable, Violation};
use crate::scheduler::{Init, Scheduler, Session};
use std::sync::{Arc, Mutex};

/// The simulation planner: the rest of the day as `rule` would run it from `snapshot` with no
/// failure from then on, recorded. It reads the run's state from the snapshot itself, so the
/// problem, the plan it revises and the budget do not change its answer (one continuation takes
/// what it takes).
pub struct Simulation<'s, 'a> {
    pub snapshot: &'s Snapshot<'a>,
    pub rule: &'s dyn Scheduler,
}

impl Planner for Simulation<'_, '_> {
    fn plan(&self, _problem: &Problem, _start: Option<&Timetable>, _budget: Budget) -> Timetable {
        let recorder = Recorder::new(self.rule);
        self.snapshot.resume_under(&recorder, Continue { params: self.snapshot.params(), failures: false });
        recorder.timetable()
    }
}

/// One re-plan: the instant, the plan made, and whether that plan satisfies the problem of the
/// rest of the day it was made for (`Problem::check`).
#[derive(Debug, Clone)]
pub struct Revision {
    pub at: f64,
    pub plan: Timetable,
    pub check: Result<(), Violation>,
}

/// The re-planning of one run: who plans, and its revisions (what [`Replanned::revisions`]
/// reads). A copy (a snapshot's continuation) keeps a log of its own, empty, so a continuation
/// never writes into the run's.
pub(super) struct Replanner {
    planner: Arc<dyn DayPlanner>,
    log: Log,
}

type Log = Arc<Mutex<Vec<Revision>>>;

impl Clone for Replanner {
    fn clone(&self) -> Self {
        Self { planner: self.planner.clone(), log: Log::default() }
    }
}

impl Replanner {
    /// The plan that replaces `current` at the failure `now` is a snapshot of: the rest of the
    /// day's problem, answered by the planner (the rule's simulation, or CP-SAT).
    pub fn revise(&self, now: &Snapshot, current: &Timetable) -> Timetable {
        let problem = now.problem();
        let plan = self.planner.replan(now, &problem, current);
        let check = problem.check(&plan);
        self.log.lock().expect("the re-plans").push(Revision { at: now.now(), plan: plan.clone(), check });
        plan
    }
}

/// `replanned:<planner>`: see the module header (`replanned:cpsat` re-plans with CP-SAT, from the
/// plan it replaces). It reads what the planning rule reads. Given a plan made beforehand (a
/// saved one, [`Replanned::by`]), each run starts from that plan instead of planning its day.
pub struct Replanned {
    planner: Arc<dyn DayPlanner>,
    name: &'static str,
    log: Log,
    plan: Option<Arc<Timetable>>,
}

impl Replanned {
    /// `replanned:<rule>`, re-planned by the rule's simulation.
    pub fn new(rule: Box<dyn Scheduler>) -> Self {
        Self::by(Arc::new(ByRule(Arc::from(rule))), None)
    }

    /// Re-planned by `planner`, starting from `plan` when given, else from the planner's day.
    pub fn by(planner: Arc<dyn DayPlanner>, plan: Option<Timetable>) -> Self {
        let name = intern(format!("{REPLANNED}{}", planner.name()));
        Self { planner, name, log: Log::default(), plan: plan.map(Arc::new) }
    }

    /// The re-plans the last run made at its failures, in order.
    pub fn revisions(&self) -> Vec<Revision> {
        self.log.lock().expect("the re-plans").clone()
    }
}

impl Scheduler for Replanned {
    fn name(&self) -> &'static str {
        self.name
    }

    fn needs(&self) -> &'static [(Input, Need)] {
        self.planner.needs()
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        let plan = self.plan.clone().unwrap_or_else(|| Arc::new(self.planner.plan_day(init)));
        self.log.lock().expect("the re-plans").clear();
        let replanner = Replanner { planner: self.planner.clone(), log: self.log.clone() };
        Box::new(Follow::replanning(plan, init, replanner))
    }
}
