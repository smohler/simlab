//! REVISING a followed plan at each failure: re-planning with the SIMULATION planner, or
//! insertion repair.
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
//!
//! `reinserted:<planner>` ([`Replanned::with`], [`Repair::Insert`]) revises the plan at the same
//! instants by INSERTION REPAIR (`planning::Insertion`): only the work the plan gives the
//! instruments that failed at the instant moves, each entry to the place, on an instrument that
//! may serve it, where inserting it costs least, its experiment weighed by the reciprocal of its
//! priced remaining work as prw and ewr price it (`priced::weighing`). The rest of the plan stays.
//! `reinserted-nd:<planner>` ([`Replanned::nondelay`]) follows each plan non-delay.

use super::planner::{ByRule, DayPlanner, Repair};
use super::{intern, Follow, Recorder};
use crate::engine::core::{Continue, Snapshot};
use crate::inputs::{Input, Need};
use crate::planning::{Budget, Insertion, Planner, Problem, Timetable, Violation};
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

/// One revision: the instant, the plan made, and whether that plan satisfies the problem of the
/// rest of the day it was made for (`Problem::check`).
#[derive(Debug, Clone)]
pub struct Revision {
    pub at: f64,
    pub plan: Timetable,
    pub check: Result<(), Violation>,
}

/// The revising of one run: who plans, how, and its revisions (what [`Replanned::revisions`]
/// reads). A copy (a snapshot's continuation) keeps a log of its own, empty, so a continuation
/// never writes into the run's.
pub(super) struct Replanner {
    planner: Arc<dyn DayPlanner>,
    repair: Repair,
    log: Log,
}

type Log = Arc<Mutex<Vec<Revision>>>;

impl Clone for Replanner {
    fn clone(&self) -> Self {
        Self { planner: self.planner.clone(), repair: self.repair, log: Log::default() }
    }
}

impl Replanner {
    /// How it revises the plan.
    pub fn repair(&self) -> Repair {
        self.repair
    }

    /// The plan that replaces `current` at the failure `now` is a snapshot of: the rest of the
    /// day's problem, answered by the planner (the rule's simulation, or CP-SAT), or `current`
    /// with the failed instruments' work inserted again.
    pub fn revise(&self, now: &Snapshot, current: &Timetable) -> Timetable {
        let problem = now.problem();
        let plan = match self.repair {
            Repair::Insert => self.reinsert(now, &problem, current),
            _ => self.planner.replan(now, &problem, current),
        };
        let check = problem.check(&plan);
        self.log.lock().expect("the re-plans").push(Revision { at: now.now(), plan: plan.clone(), check });
        plan
    }

    /// `current` repaired by insertion at the instruments that went down at the instant.
    fn reinsert(&self, now: &Snapshot, problem: &Problem, current: &Timetable) -> Timetable {
        let (failed, budget) = (now.went_down(), Budget { seconds: 0.0 });
        now.read(|lab, exps| crate::scheduler::priced::weighing(lab, exps, now.now(), |weight| Insertion { failed, weight }.plan(problem, Some(current), budget)))
    }
}

/// `replanned:<planner>` and `reinserted:<planner>`: see the module header (`replanned:cpsat`
/// re-plans with CP-SAT, from the plan it replaces). It reads what the planning rule reads. Given
/// a plan made beforehand (a saved one, [`Replanned::with`]), each run starts from that plan
/// instead of planning its day.
pub struct Replanned {
    planner: Arc<dyn DayPlanner>,
    repair: Repair,
    name: &'static str,
    log: Log,
    plan: Option<Arc<Timetable>>,
    nondelay: bool,
}

impl Replanned {
    /// `replanned:<rule>`, re-planned by the rule's simulation.
    pub fn new(rule: Box<dyn Scheduler>) -> Self {
        Self::by(Arc::new(ByRule(Arc::from(rule))), None)
    }

    /// `reinserted:<rule>`: the rule's plan, repaired by insertion at each failure.
    pub fn reinserting(rule: Box<dyn Scheduler>) -> Self {
        Self::with(Arc::new(ByRule(Arc::from(rule))), None, Repair::Insert)
    }

    /// Re-planned by `planner`, starting from `plan` when given, else from the planner's day.
    pub fn by(planner: Arc<dyn DayPlanner>, plan: Option<Timetable>) -> Self {
        Self::with(planner, plan, Repair::Replan)
    }

    /// Planned by `planner` (or `plan`, when given), revised at each failure by `repair`
    /// (re-planning or insertion; right-shift revises nothing and is `Planned`).
    pub fn with(planner: Arc<dyn DayPlanner>, plan: Option<Timetable>, repair: Repair) -> Self {
        let name = intern(format!("{}{}", repair.prefix(), planner.name()));
        Self { planner, repair, name, log: Log::default(), plan: plan.map(Arc::new), nondelay: false }
    }

    /// Each plan followed non-delay when `on` (`Form::nondelay`): `reinserted-nd:<planner>`.
    /// Re-planning has no non-delay form (`Repair::nondelay_prefix`), and asking for one panics.
    pub fn nondelay(self, on: bool) -> Self {
        let prefix = || self.repair.nondelay_prefix().expect("re-planning has no non-delay form");
        let name = if on { intern(format!("{}{}", prefix(), self.planner.name())) } else { self.name };
        Self { name, nondelay: on, ..self }
    }

    /// The revisions the last run made at its failures, in order.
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
        let replanner = Replanner { planner: self.planner.clone(), repair: self.repair, log: self.log.clone() };
        Box::new(Follow::replanning(plan, init, replanner).nondelay(self.nondelay))
    }
}
