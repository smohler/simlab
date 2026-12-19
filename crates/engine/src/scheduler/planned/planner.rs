//! WHO plans a day, and how a planned day is repaired (issue #83).
//!
//! - **The simulation planner** ([`ByRule`]): a rule's own run of the day with no failures,
//!   recorded (`plan_day`); at a re-plan, the run's snapshot continued under the rule with
//!   failures off ([`Simulation`]). Available in every build, the web page's wasm included.
//! - **CP-SAT** (`cpsat.rs`, the `cpsat` feature): OR-tools' constraint solver on the day's
//!   `planning::Problem`, for `Parameters::plan_objective` within `Parameters::plan_budget`. A
//!   build without the feature refuses it by name ([`NO_CPSAT`]).
//!
//! A [`Form`] is a planner and a repair: `planned:<planner>` follows the plan with right-shift
//! repair, `replanned:<planner>` plans the rest of the day again at each failure. `<planner>` is
//! any rule's name, or `cpsat`.

use super::{Following, Planned, Replanned, Simulation};
use crate::engine::core::Snapshot;
use crate::inputs::{Input, Need, PLANNED, REPLANNED};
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

/// A planned form: who plans, and whether it plans again at each failure (else right-shift).
#[derive(Clone)]
pub struct Form {
    pub planner: Arc<dyn DayPlanner>,
    pub replans: bool,
}

impl Form {
    /// The form `name` is (`planned:<planner>` or `replanned:<planner>`); `None` for a name that
    /// is no form. `Err` names what is wrong, fit to print.
    pub fn of(name: &str) -> Option<Result<Form, String>> {
        let (form, planner) = [PLANNED, REPLANNED].iter().find_map(|f| name.strip_prefix(f).map(|p| (*f, p)))?;
        Some(planner_named(planner, form).map(|planner| Form { planner, replans: form == REPLANNED }))
    }

    /// The rule that plans each run's own day, then follows it.
    pub fn rule(&self) -> Box<dyn Scheduler> {
        match self.replans {
            true => Box::new(Replanned::by(self.planner.clone(), None)),
            false => Box::new(Planned::by(self.planner.clone())),
        }
    }

    /// The rule that follows `plan`, made beforehand, repaired as the form repairs.
    pub fn following(&self, plan: Timetable) -> Box<dyn Scheduler> {
        match self.replans {
            true => Box::new(Replanned::by(self.planner.clone(), Some(plan))),
            false => Box::new(Following::new(plan)),
        }
    }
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
