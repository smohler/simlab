//! Recurring demand streams are TASKS (rebuild slice 7a): each one names its task, carries its
//! OWN period, and its jobs share one relative deadline no longer than that period. Before the
//! slice every stream recurred at the one `periodic_period` and no event named a task, so rms
//! had a single rate to order and dms had no task to give one D to.

use simlab::demand::{self, DemandEvent};
use simlab::parameters::Parameters;
use std::collections::BTreeMap;

fn week(period: f64, period_max: f64) -> Vec<DemandEvent> {
    let p = Parameters {
        total_experiments: 20,
        periodic_experiments: 6,
        periodic_period: period,
        periodic_period_max: period_max,
        ..Parameters::default()
    };
    demand::generate(&p, 42)
}

/// Each task's jobs, by task name.
fn tasks(events: &[DemandEvent]) -> BTreeMap<String, Vec<&DemandEvent>> {
    let mut by: BTreeMap<String, Vec<&DemandEvent>> = BTreeMap::new();
    events.iter().filter_map(|e| e.task.clone().map(|t| (t, e))).for_each(|(t, e)| by.entry(t).or_default().push(e));
    by
}

#[test]
fn every_recurring_stream_names_its_task_and_one_shot_work_names_none() {
    let events = week(240.0, 0.0);
    assert!(events.iter().all(|e| e.task.is_some() == e.period.is_some()), "a task name goes with a period, both or neither");
    assert_eq!(tasks(&events).len(), 6, "six streams, six tasks");
    assert_eq!(events.iter().filter(|e| e.period.is_none()).count(), 20, "the one-shot N is conserved");
}

#[test]
fn a_period_range_gives_each_stream_its_own_period_inside_it() {
    let events = week(120.0, 600.0);
    let periods: Vec<f64> = tasks(&events).values().map(|jobs| jobs[0].period.expect("a recurring job has a period")).collect();
    assert!(periods.iter().all(|t| (120.0..600.0).contains(t)), "periods {periods:?} outside [120, 600)");
    assert!(periods.windows(2).any(|w| w[0] != w[1]), "six streams drew one period: {periods:?}");
    for jobs in tasks(&events).values() {
        assert!(jobs.iter().all(|j| j.period == jobs[0].period), "the jobs of one task share its period");
    }
}

#[test]
fn with_the_range_off_every_stream_recurs_at_periodic_period() {
    for max in [0.0, 240.0, 100.0] {
        let events = week(240.0, max);
        assert!(events.iter().filter_map(|e| e.period).all(|t| t == 240.0), "periodic_period_max {max} must leave one period");
    }
}

/// A task's jobs share ONE relative deadline D (dms's static priority), clamped to the period.
#[test]
fn a_tasks_jobs_share_one_relative_deadline_no_longer_than_its_period() {
    let events = week(30.0, 90.0);
    for (name, jobs) in tasks(&events) {
        let d: Vec<f64> = jobs.iter().map(|j| j.deadline.expect("every generated job has a deadline") - j.time).collect();
        assert!(d.windows(2).all(|w| (w[0] - w[1]).abs() < 1e-9), "{name}: relative deadlines differ: {d:?}");
        let period = jobs[0].period.expect("a period");
        assert!(d[0] <= period + 1e-9, "{name}: D {} exceeds its period {period}", d[0]);
    }
}

/// The period draw has its own stream: a range moves no one-shot arrival.
#[test]
fn switching_the_period_range_on_moves_no_one_shot_experiment() {
    let shape = |events: &[DemandEvent]| -> Vec<(f64, usize, usize)> {
        events.iter().filter(|e| e.period.is_none()).map(|e| (e.time, e.samples, e.steps)).collect()
    };
    assert_eq!(shape(&week(120.0, 0.0)), shape(&week(120.0, 600.0)));
}
