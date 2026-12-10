//! What a rule reads: the event's own labels (no proxy), the plan's work, a task per recurring
//! job.

use super::{plan, step, LONG, MULTI, SINGLE};
use crate::demand::DemandEvent;
use crate::engine::core::views::tasks;
use crate::engine::core::{ExpView, Layout, Task};
use crate::graph::Graph;
use crate::parameters::Parameters;
use crate::paths::work::Progress;

fn event(id: usize, task: Option<&str>, period: Option<f64>) -> DemandEvent {
    DemandEvent { time: 10.0, experiment_id: id, task: task.map(str::to_string), period, deadline: Some(70.0), ..DemandEvent::default() }
}

/// A named task keeps one id across its jobs; an unnamed recurring job is its own task; a job
/// with no period has none.
#[test]
fn a_named_task_shares_one_id_and_a_one_shot_job_has_none() {
    let events = [event(0, Some("qc"), Some(60.0)), event(1, None, Some(90.0)), event(2, Some("qc"), Some(60.0)), event(3, None, None)];
    let got = tasks(&events);
    let task = |id, period| Some(Task { id, period, relative_deadline: Some(60.0) });
    assert_eq!(got, vec![task(0, 60.0), task(1, 90.0), task(0, 60.0), None]);
}

/// A task's relative deadline D is ONE number (dms's static priority): the tightest
/// `deadline - release` among its jobs that declare one, the same for every job of the task.
#[test]
fn a_tasks_relative_deadline_is_the_tightest_of_its_jobs() {
    let job = |id, time, deadline| DemandEvent { time, deadline, ..event(id, Some("qc"), Some(60.0)) };
    let got = tasks(&[job(0, 0.0, Some(100.0)), job(1, 50.0, Some(130.0)), job(2, 120.0, None)]);
    let relative: Vec<Option<f64>> = got.iter().map(|t| t.and_then(|t| t.relative_deadline)).collect();
    assert_eq!(relative, vec![Some(80.0); 3]);
}

/// Unlabelled is `None`, never a stand-in; the work is the plan's, and drops by planned minutes.
#[test]
fn the_view_carries_the_events_labels_and_the_plans_work() {
    let layout = Layout::new(&Graph::simple(&Parameters::default()));
    let p = plan(vec![step(SINGLE, &[0, 1], &[], 3.0), step(MULTI, &[0, 1], &[0], 8.0), step(LONG, &[0], &[1], 20.0)], 2, &[]);
    let e = DemandEvent { time: 5.0, experiment_id: 4, tickets: Some(7), ..DemandEvent::default() };
    let mut v = ExpView::new(&e, p.clone(), None, &layout);
    assert_eq!((v.priority, v.deadline, v.class, v.tickets, v.plates), (None, None, None, Some(7), 2));
    assert_eq!(v.work_total, 3.0 * 2.0 + 8.0 + 20.0 + 4.0, "Single per plate, Multi once, plus 1-minute ends");
    let mut done = Progress::new(&p);
    done.complete(&p, 1, 2);
    v.refresh(&done, &layout);
    assert_eq!(v.work_remaining, v.work_total - 8.0);
}
