//! CP-SAT as the day's planner (`planned:cpsat`, `replanned:cpsat`; the `cpsat` feature, which
//! links OR-tools): `planning_cpsat::CpSat` on the day's `planning::Problem` (`day_problem`), for
//! `Parameters::plan_objective` within `Parameters::plan_budget`, with the solver's fixed seed and
//! one worker, so one budget gives one plan.
//!
//! - **The day** is planned from nothing: the solver's starting solution is the problem's own
//!   order, each operation placed as early as it can go (`planning_cpsat::right_shift`), and the
//!   answer is never worse than that start.
//! - **A re-plan** starts from the plan it replaces, right-shifted onto the rest of the day.
//!
//! The problem leaves out what only delays (staffed hours, operators, preparation, carriers), so
//! where a lab has them the day runs later than the plan says, in the plan's order.

use super::planner::{DayPlanner, CPSAT};
use crate::engine::core::Snapshot;
use crate::inputs::{Input, Need};
use crate::parameters::Parameters;
use crate::planning::{Budget, Planner, Problem, Timetable};
use crate::scheduler::Init;
use simlab_planning_cpsat::{CpSat, Objective};

/// The CP-SAT planner.
pub struct ByCpSat;

/// The solver as `params` sets it, and its budget.
fn solver(params: &Parameters) -> (CpSat, Budget) {
    let objective = if params.plans_makespan() { Objective::Makespan } else { Objective::TotalTime };
    (CpSat { objective, ..CpSat::default() }, Budget { seconds: params.plan_budget })
}

impl DayPlanner for ByCpSat {
    fn name(&self) -> &'static str {
        CPSAT
    }

    fn needs(&self) -> &'static [(Input, Need)] {
        &[]
    }

    fn plan_day(&self, init: &Init) -> Timetable {
        let problem = super::day_problem(init.graph, init.params, init.events, init.seed);
        let (cpsat, budget) = solver(init.params);
        cpsat.plan(&problem, None, budget)
    }

    fn replan(&self, now: &Snapshot, problem: &Problem, current: &Timetable) -> Timetable {
        let (cpsat, budget) = solver(now.params());
        cpsat.plan(problem, Some(current), budget)
    }
}
