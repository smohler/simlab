//! simlab-planning-cpsat: a day planned by CP-SAT, OR-tools' constraint solver.
//!
//! [`CpSat`] is a [`Planner`](simlab_planning::Planner): it poses the planning crate's `Problem`
//! as a flexible job shop ([`day`]: one optional interval per candidate instrument, `NoOverlap`
//! per instrument, precedence with bench-dependent transit, [`links`]), on a clock of tenths of a
//! minute ([`grid`]), starts the search from the given timetable right-shifted to a complete,
//! feasible day ([`shift`]), and answers with the better of the two ([`answer`]).
//!
//! - **Build.** The model is built and encoded in pure Rust ([`model`], [`proto`]), so the crate
//!   compiles, and its model tests run, with no OR-tools present. Solving needs the crate's
//!   `cpsat` feature, which links OR-tools' shared library through its C entry point
//!   (`solve`; `ORTOOLS_PREFIX` names the installation, Homebrew's by default). The root's `cpsat`
//!   feature, off by default, turns it on.
//! - **Never worse than its start.** The starting solution is complete (every auxiliary variable
//!   too), or the solver would discard it; and when the solver finds nothing better within its
//!   budget, the starting solution is the answer.
//! - **Re-plans** (a problem posed with a run's state) search without presolve: from a feasible
//!   start the search improves at once, where presolving thousands of optional intervals would
//!   spend the budget before searching.
//! - **Deterministic.** The budget is the solver's deterministic time, with a fixed seed, so one
//!   seed gives one day on any machine.
//! - Not on the web page: the engine runs there as wasm, and OR-tools has no wasm build.

// Without `cpsat` nothing solves, so the model is built by the tests alone.
#![cfg_attr(not(feature = "cpsat"), allow(dead_code))]

mod answer;
mod day;
mod grid;
mod links;
mod model;
mod proto;
mod shift;
#[cfg(feature = "cpsat")]
mod solve;

#[cfg(test)]
mod eval;
#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod daytests;
#[cfg(all(test, feature = "cpsat"))]
mod solvetests;

pub use day::Objective;

use simlab_planning::{Problem, Status, Timetable};

/// The CP-SAT planner. Its `source` in a timetable is `cpsat`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CpSat {
    pub objective: Objective,
    /// The solver's random seed.
    pub seed: i32,
    /// Search workers; more than one searches interleaved, which keeps the answer deterministic.
    pub workers: i32,
}

impl Default for CpSat {
    fn default() -> Self {
        Self { objective: Objective::TotalTime, seed: 0, workers: 1 }
    }
}

/// What a timetable made here names as its source.
pub const SOURCE: &str = "cpsat";

/// Is `problem` posed from a run's state (anything fixed, bound or down, or a clock past zero)?
fn is_replan(problem: &Problem) -> bool {
    problem.now > 0.0 || !problem.down.is_empty() || problem.ops.iter().any(|o| o.status != Status::Open)
}

/// The starting solution as a timetable: `start` right-shifted onto `problem` (the problem's own
/// order without one). Feasible for `problem` by construction; what [`CpSat`] answers when the
/// solver finds nothing better.
pub fn right_shift(problem: &Problem, start: Option<&Timetable>) -> Timetable {
    let g = grid::Grid::new(problem);
    answer::timetable(&g, &shift::shift(&g, start), SOURCE)
}

#[cfg(feature = "cpsat")]
impl simlab_planning::Planner for CpSat {
    fn plan(&self, problem: &Problem, start: Option<&Timetable>, budget: simlab_planning::Budget) -> Timetable {
        let g = grid::Grid::new(problem);
        let s = shift::shift(&g, start);
        if (0..problem.ops.len()).all(|i| !g.is_open(i)) {
            return answer::timetable(&g, &s, SOURCE);
        }
        let day::Day { model, vars, start_objective } = day::build(&g, &s, self.objective);
        let search = solve::Search { work: budget.seconds, seed: self.seed, workers: self.workers, presolve: !is_replan(problem) };
        let r = solve::solve(&model.finish(), &search);
        // A malformed model is a bug here, never a reason to fall back quietly.
        assert_ne!(r.status, proto::MODEL_INVALID, "CP-SAT refused the model: {}", r.solution_info);
        let found = matches!(r.status, proto::FEASIBLE | proto::OPTIMAL) && r.objective_value <= start_objective as f64;
        let best = if found { answer::decode(&vars, &r.solution, &s) } else { s };
        answer::timetable(&g, &best, SOURCE)
    }
}
