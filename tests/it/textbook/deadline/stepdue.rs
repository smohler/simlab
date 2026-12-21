//! Issue #40: EDF and LLF on a step's OWN due time. A long-lived experiment has one deadline for
//! weeks while each of its steps is due on its own day; ranking that step by the experiment's
//! deadline is ranking it on the wrong deadline. A step that states `due` (or `expires`) is
//! ranked on that, counted from its anchor (its `release_at`, else when it joined the queue).
//!
//! Scenario, on [`LAB`]: three one-step experiments, all at 0 and all due at 5000. Experiment 0
//! is a 100-min blocker that holds the Incubator from 4.5; experiment 1's 10-min step joins at
//! 8.5, due 300 after (308.5); experiment 2's joins at 12.5, due 50 after (62.5). When the
//! Incubator frees at 104.5 both wait, 1 first. By the experiments' deadlines they tie, and FIFO
//! serves 1; by the steps' own due times 2 (62.5) goes before 1 (308.5).

use super::{INC, LAB, visit};
use crate::harness::{Run, chain, file, run};
use serde_json::Value;

/// Experiment `step` with its one step due `due` minutes after it joins; every experiment is due
/// at 5000.
fn one(minutes: f64, due: Option<f64>) -> Value {
    let mut e = chain(0.0, &[("Single/Long", minutes)]);
    e["deadline"] = 5000.0.into();
    if let Some(d) = due {
        e["steps"][0]["due"] = d.into();
    }
    e
}

fn contest(rule: &str) -> Run {
    run(rule, LAB, &file(vec![one(100.0, None), one(10.0, Some(300.0)), one(10.0, Some(50.0))]))
}

/// Preconditions, then: the step due first takes the freed Incubator.
fn urgent_first(rule: &str) {
    let r = contest(rule);
    let (one, two) = (visit(&r, 1, INC, 0), visit(&r, 2, INC, 0));
    assert!(one.arrive < two.arrive && two.arrive < 104.5, "precondition: both wait at 104.5, experiment 1 first ({} < {})", one.arrive, two.arrive);
    assert!(two.start < one.start, "{rule}: the step due at 62.5 goes before the one due at 308.5; started {} and {}", two.start, one.start);
}

#[test]
fn edf_ranks_a_step_on_its_own_due_time() {
    urgent_first("edf");
}

#[test]
fn llf_ranks_a_step_on_its_own_laxity() {
    urgent_first("llf");
}

/// A file whose experiments carry no deadline but whose steps state due times runs under edf
/// (it was refused: "every experiment needs a deadline"), and is ranked on those due times.
#[test]
fn step_due_times_satisfy_edfs_need_for_a_deadline() {
    let bare = |minutes: f64, due: Option<f64>| {
        let mut e = one(minutes, due);
        e.as_object_mut().unwrap().remove("deadline");
        e
    };
    let r = run("edf", LAB, &file(vec![bare(100.0, Some(5000.0)), bare(10.0, Some(300.0)), bare(10.0, Some(50.0))]));
    assert!(visit(&r, 2, INC, 0).start < visit(&r, 1, INC, 0).start);
}
