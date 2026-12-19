//! The CP-SAT planner (`planning_cpsat::CpSat`) on a seeded day of the engine's: only with the
//! `cpsat` feature, which links OR-tools (`cargo test --features cpsat --test it cpsat`).

use super::timetable::day;
use simlab::planning::{Budget, Planner, Problem, Timetable};
use simlab::planning_cpsat::{CpSat, Objective, right_shift};
use simlab::scheduler::{self, day_problem, plan_day};
use std::collections::BTreeMap;

/// The sum over experiments of each one's last planned end.
fn total(p: &Problem, t: &Timetable) -> f64 {
    let (index, mut last) = (p.index(), BTreeMap::new());
    for (&n, seq) in &t.sequences {
        for e in seq {
            let op = &p.ops[index[&e.key]];
            let end = e.start.expect("timed") + op.minutes(n).expect("eligible");
            let l = last.entry(op.key.exp).or_insert(0.0_f64);
            *l = l.max(end);
        }
    }
    last.values().sum()
}

/// A day of 150 experiments planned from a rule's recorded run: every constraint of the day's
/// problem holds, and the total time to result is no worse than that run right-shifted.
#[test]
fn a_seeded_day_planned_by_cp_sat_satisfies_its_problem() {
    let (g, p, ev) = day("srtf", 3);
    let recorded = plan_day(&g, &p, &ev, 3, &*scheduler::from_name("srtf"));
    let problem = day_problem(&g, &p, &ev, 3);
    let t = CpSat::default().plan(&problem, Some(&recorded), Budget { seconds: 5.0 });
    assert_eq!(problem.check(&t), Ok(()));
    assert_eq!(t.len(), problem.ops.len(), "every operation placed");
    let start = right_shift(&problem, Some(&recorded));
    assert!(total(&problem, &t) <= total(&problem, &start) + 1e-6);
}

/// With no timetable to start from, and for the makespan, the plan still satisfies its problem.
#[test]
fn a_seeded_day_planned_from_nothing_satisfies_its_problem() {
    let (g, p, ev) = day("fcfs", 5);
    let problem = day_problem(&g, &p, &ev, 5);
    let t = CpSat { objective: Objective::Makespan, ..CpSat::default() }.plan(&problem, None, Budget { seconds: 2.0 });
    assert_eq!(problem.check(&t), Ok(()));
}

/// The rest of a day from a run's snapshot after failures (fixed, bound and down work), planned
/// by CP-SAT from the rule's own continuation: it satisfies that problem, and is no worse.
#[test]
fn the_rest_of_a_day_after_failures_planned_by_cp_sat_satisfies_its_problem() {
    let (g, mut p, ev) = day("srtf", 4);
    (p.fail_rate, p.downtime) = (0.1, 90.0);
    let rule = scheduler::from_name("srtf");
    let snap = simlab::engine::snapshot(&g, &p, &ev, 4, &*rule, 120.0);
    let problem = snap.problem();
    assert!(!problem.down.is_empty(), "precondition: something is down");
    let own = scheduler::Simulation { snapshot: &snap, rule: &*rule }.plan(&problem, None, Budget { seconds: 0.0 });
    let t = CpSat::default().plan(&problem, Some(&own), Budget { seconds: 2.0 });
    assert_eq!(problem.check(&t), Ok(()));
    assert!(total(&problem, &t) <= total(&problem, &right_shift(&problem, Some(&own))) + 1e-6);
}
