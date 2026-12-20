//! A day's plan, saved and followed (issue #83, with `planning::Timetable`'s JSON): plan once
//! (with CP-SAT, that is the costly part), then follow the plan as often as wanted: under other
//! failure rates or downtimes, say, which leave the day itself alone.

use super::super::args::Cli;
use super::fail;
use simlab::demand::DemandEvent;
use simlab::graph::Graph;
use simlab::parameters::Parameters;
use simlab::planning::Timetable;
use simlab::scheduler::{day_problem, Following, Form, Init, Scheduler};
use std::path::Path;

/// The day a single run is given: its lab, work and seed.
pub struct Day<'a> {
    pub params: &'a Parameters,
    pub graph: &'a Graph,
    pub events: &'a [DemandEvent],
    pub seed: u64,
}

/// The rule a single run follows when a plan is saved or followed; `None` otherwise.
pub fn rule(day: &Day, cli: &Cli) -> Option<Box<dyn Scheduler>> {
    if let Some(path) = &cli.plan.save_plan {
        return Some(save(day, path));
    }
    cli.plan.follow_plan.as_ref().map(|path| follow(day, path, cli))
}

/// `--save-plan`: the planned form's day, planned, written, and followed as the form follows it.
fn save(day: &Day, path: &Path) -> Box<dyn Scheduler> {
    let form = form(&day.params.scheduler_type).unwrap_or_else(|| fail(&format!("--save-plan saves a planned day: give --scheduler {FORMS}")));
    let init = Init { seed: day.seed, graph: day.graph, params: day.params, events: day.events, now: 0.0 };
    let plan = form.planner.plan_day(&init);
    plan.save(path).unwrap_or_else(|e: String| fail(&e));
    println!("Plan:            {} entries planned by {}, written to {}", plan.len(), plan.source, path.display());
    form.following(plan)
}

/// The planned forms, as a message names them.
const FORMS: &str = "planned:<planner>, replanned:<planner>, reinserted:<planner>, planned-nd:<planner> or reinserted-nd:<planner>";

/// `--follow-plan`: the saved plan, if it is one of this day, followed with right-shift repair,
/// re-planned or repaired by insertion as `--scheduler replanned:<planner>` or `reinserted:<planner>` says,
/// and non-delay under `planned-nd:<planner>` or `reinserted-nd:<planner>`.
fn follow(day: &Day, path: &Path, cli: &Cli) -> Box<dyn Scheduler> {
    let plan = Timetable::load(path).unwrap_or_else(|e: String| fail(&e));
    if let Err(v) = day_problem(day.graph, day.params, day.events, day.seed).check(&plan) {
        fail(&format!("{} is not a plan of this run's day (its lab, work and seed): {v}", path.display()));
    }
    match form(&day.params.scheduler_type) {
        Some(f) => f.following(plan),
        None if cli.scheduler.is_some() => fail(&format!("--follow-plan follows the saved plan; --scheduler may only say how it is repaired: {FORMS}")),
        None => Box::new(Following::new(plan)),
    }
}

/// The planned form `name` is, if it is one (`--scheduler` has already refused a bad one).
fn form(name: &str) -> Option<Form> {
    Form::of(name).map(|f| f.unwrap_or_else(|e: String| fail(&e)))
}
