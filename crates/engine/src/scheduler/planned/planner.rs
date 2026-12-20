//! WHO plans a day, and how a planned day is repaired (issue #83).
//!
//! - **The simulation planner** ([`ByRule`]): a rule's own run of the day with no failures,
//!   recorded (`plan_day`); at a re-plan, the run's snapshot continued under the rule with
//!   failures off ([`Simulation`]). Available in every build, the web page's wasm included.
//! - **CP-SAT** (`cpsat.rs`, the `cpsat` feature): OR-tools' constraint solver on the day's
//!   `planning::Problem`, for `Parameters::plan_objective` within `Parameters::plan_budget`. A
//!   build without the feature refuses it by name ([`NO_CPSAT`]).
//!
//! A [`Form`] is a planner and a [`Repair`]: `planned:<planner>` follows the plan with right-shift
//! repair, `replanned:<planner>` plans the rest of the day again at each failure, and
//! `reinserted:<planner>` moves only the failed instrument's work, each entry to where inserting
//! it costs least (`planning::Insertion`). `<planner>` is any rule's name, or `cpsat`.
//!
//! Right-shift and insertion repair each have a NON-DELAY form (`planned-nd:<planner>`,
//! `reinserted-nd:<planner>`, [`Form::nondelay`]): the plan is followed as it is (its routing,
//! its admission order, each instrument's order of what it serves), but no instrument idles while
//! a plate waits in its queue. The suffix goes on the repair's prefix because the prefix is what
//! says how the plan is followed; the planner after the colon is unchanged.

use super::{Following, Planned, Replanned, Simulation};
use crate::engine::core::Snapshot;
use crate::inputs::{Input, Need, PLANNED, PLANNED_ND, REINSERTED, REINSERTED_ND, REPLANNED};
use crate::planning::{Budget, Planner, Problem, Timetable};
use crate::scheduler::{Init, Scheduler};
use std::sync::Arc;

/// The planner's name for CP-SAT in a planned rule's name: `planned:cpsat`, `replanned:cpsat`.
pub const CPSAT: &str = "cpsat";

/// What a build without CP-SAT says when asked for it.
pub const NO_CPSAT: &str = "this build has no CP-SAT planner (it links OR-tools, so a plain build, CI and the web page go without): \
     use the simlab command line from `just update::cli` or `just build::cli-cpsat` (`brew install or-tools` first), or the desktop app, \
     or plan with a rule's simulation (planned:<rule>, replanned:<rule>)";

/// Who plans a day: see the module header.
pub trait DayPlanner: Send + Sync {
    /// Its name in a planned rule's name: the rule's, or `cpsat`.
    fn name(&self) -> &'static str;

    /// What a rule it plans for reads: what the planning rule ranks on (CP-SAT reads none).
    fn needs(&self) -> &'static [(Input, Need)];

    /// The day `init` opens, planned from its start.
    fn plan_day(&self, init: &Init) -> Timetable;

    /// The rest of the day, planned again at a failure: `now` is the run there, `problem` the
    /// rest of the day read from it (`Snapshot::problem`), `current` the plan it replaces.
    fn replan(&self, now: &Snapshot, problem: &Problem, current: &Timetable) -> Timetable;
}

/// The simulation planner of a rule.
pub struct ByRule(pub Arc<dyn Scheduler>);

impl DayPlanner for ByRule {
    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn needs(&self) -> &'static [(Input, Need)] {
        self.0.needs()
    }

    fn plan_day(&self, init: &Init) -> Timetable {
        super::plan_day(init.graph, init.params, init.events, init.seed, &*self.0)
    }

    fn replan(&self, now: &Snapshot, problem: &Problem, current: &Timetable) -> Timetable {
        Simulation { snapshot: now, rule: &*self.0 }.plan(problem, Some(current), Budget { seconds: f64::INFINITY })
    }
}

/// How a followed plan meets a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repair {
    /// Right-shift (`planned:`): the work waits for its instrument, every sequence keeps its order.
    Shift,
    /// Re-planning (`replanned:`): the rest of the day is planned again by the planner.
    Replan,
    /// Insertion repair (`reinserted:`): only the failed instrument's work moves.
    Insert,
}

impl Repair {
    /// Its name in a day's figures (`engine::DayPlan::repair`).
    pub fn name(self) -> &'static str {
        match self {
            Repair::Shift => "right-shift",
            Repair::Replan => "re-plan",
            Repair::Insert => "insertion",
        }
    }

    /// Its prefix in a rule's name.
    pub fn prefix(self) -> &'static str {
        match self {
            Repair::Shift => PLANNED,
            Repair::Replan => REPLANNED,
            Repair::Insert => REINSERTED,
        }
    }

    /// Its prefix in the name of its non-delay form, where it has one: re-planning has none.
    pub fn nondelay_prefix(self) -> Option<&'static str> {
        match self {
            Repair::Shift => Some(PLANNED_ND),
            Repair::Replan => None,
            Repair::Insert => Some(REINSERTED_ND),
        }
    }
}

/// A planned form: who plans, and how a failure is met.
#[derive(Clone)]
pub struct Form {
    pub planner: Arc<dyn DayPlanner>,
    pub repair: Repair,
    /// Followed non-delay: an instrument never idles while a plate waits in its queue
    /// (`Session::wait` is never yes). Its next planned entry is served if there; else an entry
    /// its plan does not hold there; else the waiting entry its sequence comes to first.
    pub nondelay: bool,
}

impl Form {
    /// The form `name` is (`planned:`, `replanned:`, `reinserted:`, `planned-nd:` or
    /// `reinserted-nd:`, then a planner); `None` for a name that is no form. `Err` names what is
    /// wrong, fit to print.
    pub fn of(name: &str) -> Option<Result<Form, String>> {
        let (repair, nondelay, prefix) = forms().find(|(.., prefix)| name.starts_with(prefix))?;
        Some(planner_named(&name[prefix.len()..], prefix).map(|planner| Form { planner, repair, nondelay }))
    }

    /// The rule that plans each run's own day, then follows it.
    pub fn rule(&self) -> Box<dyn Scheduler> {
        match self.repair {
            Repair::Shift => Box::new(Planned::by(self.planner.clone()).nondelay(self.nondelay)),
            repair => Box::new(Replanned::with(self.planner.clone(), None, repair).nondelay(self.nondelay)),
        }
    }

    /// The rule that follows `plan`, made beforehand, repaired as the form repairs.
    pub fn following(&self, plan: Timetable) -> Box<dyn Scheduler> {
        match self.repair {
            Repair::Shift => Box::new(Following::new(plan).nondelay(self.nondelay)),
            repair => Box::new(Replanned::with(self.planner.clone(), Some(plan), repair).nondelay(self.nondelay)),
        }
    }
}

/// Every form: its repair, whether it is non-delay, and its prefix.
fn forms() -> impl Iterator<Item = (Repair, bool, &'static str)> {
    let repairs = [Repair::Shift, Repair::Replan, Repair::Insert];
    let nondelay = repairs.into_iter().filter_map(|r| r.nondelay_prefix().map(|p| (r, true, p)));
    repairs.into_iter().map(|r| (r, false, r.prefix())).chain(nondelay)
}

/// The planner `name` names in `<form><name>`: CP-SAT for `cpsat` (where built), else the
/// simulation planner of a plain rule, never another form.
fn planner_named(name: &str, form: &str) -> Result<Arc<dyn DayPlanner>, String> {
    if name == CPSAT {
        return cpsat().map_err(|why| format!("unknown scheduler '{form}{name}': {why}"));
    }
    if crate::inputs::planner_of(name) != name {
        return Err(format!("unknown scheduler '{form}{name}': a day is planned with a rule or cpsat, e.g. {form}srtf"));
    }
    let rule = crate::scheduler::try_from_name(name).map_err(|e| e.replacen(&format!("'{name}'"), &format!("'{form}{name}'"), 1))?;
    Ok(Arc::new(ByRule(Arc::from(rule))))
}

#[cfg(feature = "cpsat")]
fn cpsat() -> Result<Arc<dyn DayPlanner>, &'static str> {
    Ok(Arc::new(super::cpsat::ByCpSat))
}

#[cfg(not(feature = "cpsat"))]
fn cpsat() -> Result<Arc<dyn DayPlanner>, &'static str> {
    Err(NO_CPSAT)
}
