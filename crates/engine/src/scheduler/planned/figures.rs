//! The plan's own figures (`engine::DayPlan`, issue #83): what the plan a run starts from says
//! the day will take, read off its planned starts on the day's problem (`day_problem`,
//! `Problem::planned_ends`), counted as `Results` counts what happened.

use super::problem::derived;
use crate::engine::DayPlan;
use crate::planning::Timetable;
use crate::scheduler::Init;
use std::collections::BTreeMap;

/// The figures `plan` gives the day `init` opens, with no re-plan yet.
pub(super) fn day_plan(init: &Init, plan: &Timetable) -> DayPlan {
    let ends = super::day_problem(init.graph, init.params, init.events, init.seed).planned_ends(plan);
    let (result_time, makespan) = ends.map_or((None, None), |ends| figures(init, &ends));
    DayPlan { planner: plan.source.clone(), result_time, makespan, replans: 0, repair: "right-shift".into() }
}

/// The mean of each counted experiment's planned end less its submission (submitted from the
/// warm-up on, not derived), and the last planned end less the first submission.
fn figures(init: &Init, ends: &BTreeMap<usize, f64>) -> (Option<f64>, Option<f64>) {
    let own = || init.events.iter().filter(|e| !derived(e));
    let counted = own().filter(|e| e.time >= init.params.warmup);
    let spans: Vec<f64> = counted.filter_map(|e| ends.get(&e.experiment_id).map(|end| end - e.time)).collect();
    let first = own().map(|e| e.time).fold(f64::INFINITY, f64::min);
    let last = ends.values().copied().fold(f64::NEG_INFINITY, f64::max);
    let mean = (!spans.is_empty()).then(|| spans.iter().sum::<f64>() / spans.len() as f64);
    (mean, (first.is_finite() && last.is_finite()).then_some(last - first))
}
