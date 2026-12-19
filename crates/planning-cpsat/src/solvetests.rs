//! CP-SAT itself: built and run only with the `cpsat` feature (OR-tools installed).

use crate::fixtures::{key, makespan, near_far, random_day, replan, total};
use crate::{CpSat, Objective, right_shift};
use simlab_planning::{Budget, Planner, Problem, Status, Timetable, Visit};

const BUDGET: Budget = Budget { seconds: 5.0 };

fn planner(objective: Objective) -> CpSat {
    CpSat { objective, ..CpSat::default() }
}

#[test]
fn a_small_day_is_planned_to_its_known_optimal_makespan() {
    let p = near_far();
    let t = planner(Objective::Makespan).plan(&p, None, BUDGET);
    assert_eq!(p.check(&t), Ok(()));
    assert_eq!(makespan(&p, &t), 22.0);
    assert_eq!(t.source, "cpsat");
}

#[test]
fn a_small_day_is_planned_to_its_known_optimal_total() {
    let p = near_far();
    let t = planner(Objective::TotalTime).plan(&p, None, BUDGET);
    assert_eq!(p.check(&t), Ok(()));
    assert_eq!(total(&p, &t), 37.0);
}

/// Started from a plan that waits for the down instrument (makespan 37), the re-plan finds 32.
#[test]
fn a_replan_finds_the_known_optimum_around_a_repair() {
    let p = replan();
    let mut start = Timetable::new("hand");
    start.push(2, key(0, 0, Visit::Process, Some(0)), Some(6.0));
    start.push(1, key(1, 0, Visit::Process, Some(0)), Some(3.0));
    assert_eq!(makespan(&p, &right_shift(&p, Some(&start))), 37.0);
    let t = planner(Objective::Makespan).plan(&p, Some(&start), BUDGET);
    assert_eq!(p.check(&t), Ok(()));
    assert_eq!(makespan(&p, &t), 32.0);
}

/// `p` posed at minute `now` from its right-shifted plan: what ended by then is fixed, what began
/// is running (fixed too), and instrument 3 is down for an hour.
fn midway(p: &Problem, plan: &Timetable, now: f64) -> Problem {
    let mut q = p.clone();
    q.now = now;
    let index = q.index();
    for (&n, seq) in &plan.sequences {
        for e in seq.iter().filter(|e| e.start.expect("timed") < now) {
            let i = index[&e.key];
            let s = e.start.expect("timed");
            q.fix(i, n, s, s + q.ops[i].minutes(n).expect("eligible"));
        }
    }
    q.down.insert(3, now + 60.0);
    q
}

/// The re-plan of a seeded day at minute 30 under `objective`, against its start's.
fn replanned(seed: u64, objective: Objective) -> (f64, f64) {
    let p = random_day(seed, 20);
    let plan = right_shift(&p, None);
    let q = midway(&p, &plan, 30.0);
    assert!(q.ops.iter().any(|o| matches!(o.status, Status::Fixed { .. })), "seed {seed}: something is fixed");
    let start = right_shift(&q, Some(&plan));
    let t = planner(objective).plan(&q, Some(&plan), Budget { seconds: 1.0 });
    assert_eq!(q.check(&t), Ok(()), "seed {seed} {objective:?}");
    match objective {
        Objective::TotalTime => (total(&q, &t), total(&q, &start)),
        Objective::Makespan => (makespan(&q, &t), makespan(&q, &start)),
    }
}

#[test]
fn a_replan_is_never_worse_than_its_start_and_satisfies_its_problem() {
    let mut better = 0;
    for seed in 1..=3 {
        for objective in [Objective::TotalTime, Objective::Makespan] {
            let (got, was) = replanned(seed, objective);
            assert!(got <= was + 1e-9, "seed {seed} {objective:?}: {got} worse than its start {was}");
            better += usize::from(got < was - 1e-9);
        }
    }
    assert!(better > 0, "the search improved on no start at all");
}

#[test]
fn a_whole_day_satisfies_its_problem_and_beats_the_right_shift() {
    let p = random_day(7, 25);
    let t = planner(Objective::TotalTime).plan(&p, None, BUDGET);
    assert_eq!(p.check(&t), Ok(()));
    assert!(total(&p, &t) < total(&p, &right_shift(&p, None)));
}

#[test]
fn one_seed_gives_one_day() {
    let p = random_day(3, 20);
    for workers in [1, 4] {
        let cp = CpSat { workers, seed: 11, ..CpSat::default() };
        let budget = Budget { seconds: 1.0 };
        assert_eq!(cp.plan(&p, None, budget), cp.plan(&p, None, budget), "{workers} workers");
    }
}
