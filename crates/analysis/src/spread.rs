//! One lab and one week on several SEEDS (issue #33): each figure's mean and its range, so a
//! decision does not rest on one draw. A seed redraws everything a run draws (arrivals and plans
//! of a generated week, a file's counted arrivals, failures, breakdowns, instruments' own times,
//! the rule's own draws); the lab and the file stay. Nothing is graded: the range is shown.

use crate::engine::Results;

/// One figure over the seeds: its mean, least and greatest. Over the runs that have it (a
/// deadline share only where some experiment has a deadline).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Figure {
    pub name: String,
    pub mean: f64,
    pub min: f64,
    pub max: f64,
}

/// A figure read off one run, when the run has it.
type Read = fn(&Results) -> Option<f64>;

/// The run-wide figures, in the order they print; the carrier ones only on a lab with carriers.
const FIGURES: [(&str, Read); 15] = [
    ("Avg to result (min)", |r| Some(r.avg_result_time)),
    ("Makespan (min)", |r| r.makespan),
    ("Avg time (min)", |r| Some(r.avg_time)),
    ("Avg backlog (min)", |r| Some(r.avg_backlog_time)),
    ("Exec efficiency (%)", |r| Some(r.execution_efficiency)),
    ("Facility util (%)", |r| Some(r.facility_utilization)),
    ("Deadlines met (%)", |r| (r.deadlines.with > 0).then(|| 100.0 * r.deadlines.met as f64 / r.deadlines.with as f64)),
    ("Completed", |r| Some(r.completed as f64)),
    ("Expired visits", |r| Some(r.expired as f64)),
    ("Not performed", |r| Some(r.abandoned as f64)),
    ("Late deliveries per exp", |r| r.carriers.as_ref().map(|c| c.per_experiment.late_deliveries)),
    ("Late minutes per exp", |r| r.carriers.as_ref().map(|c| c.per_experiment.late_minutes)),
    ("Holding minutes per exp", |r| r.carriers.as_ref().map(|c| c.per_experiment.holding_minutes)),
    ("Blocked minutes per exp", |r| r.carriers.as_ref().map(|c| c.per_experiment.blocked_minutes)),
    ("Busiest carrier busy (%)", |r| r.carriers.as_ref().map(|c| c.per_experiment.busiest_pct)),
];

/// Every figure over `runs`: the run-wide ones, then each named step's expired share, mean wait
/// and late finishes.
pub fn figures(runs: &[Results]) -> Vec<Figure> {
    let mut out: Vec<Figure> = FIGURES.iter().filter_map(|(name, read)| figure(name, runs.iter().filter_map(read))).collect();
    let names: Vec<String> = runs.first().map_or_else(Vec::new, |r| r.by_step.iter().map(|s| s.name.clone()).collect());
    for name in names {
        let rows = || runs.iter().filter_map(|r| r.by_step.iter().find(|s| s.name == name));
        let share = |s: &crate::engine::StepResult| (s.visits > 0).then(|| 100.0 * s.expired as f64 / s.visits as f64);
        out.extend(figure(&format!("{name}: expired (%)"), rows().filter_map(share)));
        out.extend(figure(&format!("{name}: wait (min)"), rows().map(|s| s.avg_wait)));
        out.extend(figure(&format!("{name}: late finishes"), rows().map(|s| s.late_finishes as f64)));
    }
    out
}

/// `values` as one figure; `None` when there are none.
fn figure(name: &str, values: impl Iterator<Item = f64>) -> Option<Figure> {
    let v: Vec<f64> = values.collect();
    if v.is_empty() {
        return None;
    }
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    let (min, max) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &x| (lo.min(x), hi.max(x)));
    Some(Figure { name: name.into(), mean, min, max })
}

#[cfg(test)]
mod tests {
    use super::figure;

    #[test]
    fn a_figure_is_its_mean_and_range() {
        let f = figure("x", [1.0, 9.0, 2.0].into_iter()).unwrap();
        assert_eq!((f.mean, f.min, f.max), (4.0, 1.0, 9.0));
        assert!(figure("none", std::iter::empty()).is_none());
    }
}
