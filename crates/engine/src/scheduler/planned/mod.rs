//! Days planned before they run (the timetable is `planning::Timetable`).
//!
//! - [`record`]: any rule, run as itself, with the timetable its run produced written down;
//!   [`plan_day`] is "plan the day with rule X": a run of X with no failures, recorded.
//! - `follow`: a timetable followed with right-shift repair; or NON-DELAY (`planned-nd:<rule>`,
//!   `reinserted-nd:<rule>`, `nondelay` on each rule here), where no instrument idles while a
//!   plate waits in its queue.
//! - [`Planned`] (`planned:<rule>`, e.g. `planned:srtf`): plan the day with the rule, then follow
//!   that timetable; [`Following`]: follow a timetable made beforehand (a saved one).
//! - [`replan`]: [`Replanned`] (`replanned:<rule>`): the same, but at each failure the rest of
//!   the day is planned again from the run as it stands, by the [`Simulation`] planner; and
//!   (`reinserted:<rule>`, [`Repair::Insert`]) only the failed instrument's work is inserted
//!   again where it costs least (`planning::Insertion`).
//! - [`planner`]: who plans ([`DayPlanner`]: a rule's simulation, or CP-SAT, `planned:cpsat` and
//!   `replanned:cpsat`, in `cpsat.rs` with the `cpsat` feature), and a name's [`Form`].
//! - [`problem`]: the day as a `planning::Problem` ([`day_problem`]), what any timetable of it
//!   must satisfy (`Problem::check`); `figures`: the plan's own figures (`engine::DayPlan`).

mod book;
#[cfg(feature = "cpsat")]
mod cpsat;
mod figures;
mod follow;
pub mod planner;
pub mod problem;
pub mod record;
pub mod replan;

pub use planner::{ByRule, DayPlanner, Form, Repair, CPSAT, NO_CPSAT};
pub use problem::day_problem;
pub use replan::{Replanned, Revision, Simulation};
pub use record::{key_of, Recorder};

use super::{Init, Scheduler, Session};
use crate::demand::DemandEvent;
use crate::graph::Graph;
use crate::inputs::{Input, Need, PLANNED, PLANNED_ND};
use crate::parameters::Parameters;
use crate::planning::Timetable;
use follow::Follow;
use std::sync::Arc;

/// The timetable `rule` gives the day of `events` on `graph`: its run with seed `seed` and no
/// failures (no drawn failures, refusals or breakdowns), recorded.
pub fn plan_day(graph: &Graph, params: &Parameters, events: &[DemandEvent], seed: u64, rule: &dyn Scheduler) -> Timetable {
    let (graph, params) = failure_free(graph, params);
    let recorder = Recorder::new(rule);
    crate::engine::run(&graph, &params, events, seed, &recorder);
    recorder.timetable()
}

/// `graph` and `params` with every failure off: the run's rate, and each instrument's own rate
/// and calendar breakdowns.
pub(crate) fn failure_free(graph: &Graph, params: &Parameters) -> (Graph, Parameters) {
    let mut graph = graph.clone();
    for node in &mut graph.nodes {
        (node.ops.fail_rate, node.ops.mtbf) = (Some(0.0), None);
    }
    (graph, Parameters { fail_rate: 0.0, ..params.clone() })
}

/// `planned:<planner>`: each run first plans its day (`DayPlanner::plan_day`, on the run's own
/// lab, experiments and seed: `planned:srtf` is srtf's failure-free run, `planned:cpsat` CP-SAT's
/// plan), then follows that timetable with right-shift repair. It reads what the planning rule
/// reads. A session opened mid-run (a policy switch) plans the whole day from its start all the same.
pub struct Planned {
    planner: Arc<dyn DayPlanner>,
    name: &'static str,
    nondelay: bool,
}

impl Planned {
    /// `planned:<rule>`, the simulation planner of `rule`.
    pub fn new(rule: Box<dyn Scheduler>) -> Self {
        Self::by(Arc::new(ByRule(Arc::from(rule))))
    }

    pub fn by(planner: Arc<dyn DayPlanner>) -> Self {
        let name = intern(format!("{PLANNED}{}", planner.name()));
        Self { planner, name, nondelay: false }
    }

    /// `planned-nd:<planner>` when `on`: the plan followed non-delay (`Form::nondelay`).
    pub fn nondelay(self, on: bool) -> Self {
        let name = if on { intern(format!("{PLANNED_ND}{}", self.planner.name())) } else { self.name };
        Self { name, nondelay: on, ..self }
    }
}

impl Scheduler for Planned {
    fn name(&self) -> &'static str {
        self.name
    }

    fn needs(&self) -> &'static [(Input, Need)] {
        self.planner.needs()
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        Box::new(Follow::new(Arc::new(self.planner.plan_day(init)), init).nondelay(self.nondelay))
    }
}

/// A timetable made beforehand, followed with right-shift repair; named `planned:<its source>`,
/// or `planned-nd:<its source>` followed non-delay.
pub struct Following {
    plan: Arc<Timetable>,
    name: &'static str,
    nondelay: bool,
}

impl Following {
    pub fn new(plan: Timetable) -> Self {
        let name = intern(format!("{PLANNED}{}", plan.source));
        Self { plan: Arc::new(plan), name, nondelay: false }
    }

    /// Followed non-delay when `on` (`Form::nondelay`).
    pub fn nondelay(self, on: bool) -> Self {
        let name = if on { intern(format!("{PLANNED_ND}{}", self.plan.source)) } else { self.name };
        Self { name, nondelay: on, ..self }
    }
}

impl Scheduler for Following {
    fn name(&self) -> &'static str {
        self.name
    }

    fn session(&self, init: &Init) -> Box<dyn Session> {
        Box::new(Follow::new(self.plan.clone(), init).nondelay(self.nondelay))
    }
}

/// `name` for the life of the process: a rule's name is `&'static`. Each distinct name is kept
/// once (at most one per rule and per saved timetable's source).
fn intern(name: String) -> &'static str {
    static NAMES: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut names = NAMES.lock().expect("the planned rules' names");
    if let Some(&known) = names.iter().find(|n| **n == name) {
        return known;
    }
    let new: &'static str = Box::leak(name.into_boxed_str());
    names.push(new);
    new
}
