//! The model and its starting solution, without a solver: every test here runs with no OR-tools.

use crate::day::{Objective, build};
use crate::eval;
use crate::fixtures::{key, makespan, moved, near_far, random_day, replan};
use crate::grid::{Grid, ticks};
use crate::shift::shift;
use crate::{answer, right_shift};
use simlab_planning::{Problem, Timetable, Visit};

/// Every problem the tests use, named.
fn problems() -> Vec<(String, Problem)> {
    let mut out = vec![("near_far".to_string(), near_far()), ("replan".to_string(), replan()), ("moved".to_string(), moved())];
    out.extend((1..=6).map(|s| (format!("random_day({s})"), random_day(s, 12))));
    out
}

#[test]
fn ticks_round_up_to_a_tenth_and_forgive_float_noise() {
    assert_eq!(ticks(0.3), 3);
    assert_eq!(ticks(0.1 + 0.2), 3);
    assert_eq!(ticks(0.31), 4);
    assert_eq!(ticks(0.0), 0);
}

#[test]
fn the_starting_solution_satisfies_the_whole_model() {
    for (name, p) in problems() {
        for objective in [Objective::TotalTime, Objective::Makespan] {
            let g = Grid::new(&p);
            let day = build(&g, &shift(&g, None), objective);
            let m = day.model.finish();
            let hint = m.solution_hint.clone().expect("a hint");
            assert_eq!(hint.values.len(), m.variables.len(), "{name}: the hint names every variable");
            assert_eq!(eval::check(&m, &hint.values), Ok(()), "{name} {objective:?}");
            assert_eq!(eval::objective(&m, &hint.values), day.start_objective, "{name}");
        }
    }
}

#[test]
fn the_right_shift_satisfies_its_problem() {
    for (name, p) in problems() {
        let t = right_shift(&p, None);
        assert_eq!(p.check(&t), Ok(()), "{name}");
        let shifted_again = right_shift(&p, Some(&t));
        assert_eq!(p.check(&shifted_again), Ok(()), "{name}");
    }
}

/// A feasible timetable right-shifted is itself: same routes, order and starts.
#[test]
fn a_feasible_start_is_kept_as_it_is() {
    for (name, p) in problems() {
        let t = right_shift(&p, None);
        assert_eq!(right_shift(&p, Some(&t)), t, "{name}");
    }
}

/// The start's routes and order hold even where the problem's own order would do better.
#[test]
fn the_right_shift_follows_the_start_it_is_given() {
    let p = near_far();
    let mut start = Timetable::new("hand");
    start.push(0, key(1, 0, Visit::Retrieve, Some(0)), Some(0.0));
    start.push(0, key(0, 0, Visit::Retrieve, Some(0)), Some(1.0));
    start.push(1, key(1, 0, Visit::Process, Some(0)), Some(2.0));
    start.push(1, key(0, 0, Visit::Process, Some(0)), Some(12.0));
    start.push(0, key(1, 0, Visit::Return, Some(0)), Some(13.0));
    start.push(0, key(0, 0, Visit::Return, Some(0)), Some(23.0));
    let t = right_shift(&p, Some(&start));
    let order: Vec<_> = t.sequence(1).iter().map(|e| e.key.exp).collect();
    assert_eq!(order, vec![1, 0]);
    assert_eq!(t.admission, vec![1, 0]);
    assert_eq!(makespan(&p, &t), 24.0);
    assert_eq!(p.check(&t), Ok(()));
}

/// A re-plan names only the work still to place, and admits no experiment already started.
#[test]
fn a_replan_names_only_open_work() {
    let p = replan();
    let t = right_shift(&p, None);
    assert_eq!(t.len(), 4);
    assert!(t.admission.is_empty());
    assert_eq!(t.routes()[&key(0, 0, Visit::Process, Some(0))], 2, "bound to node 2");
    let g = Grid::new(&p);
    assert_eq!(answer::timetable(&g, &shift(&g, None), "x").len(), 4);
}

/// The down instrument and the bound one are respected: the starting solution puts plate 1 on
/// node 2 after plate 0 (node 1 is down until 25), for a makespan of 32.
#[test]
fn a_replan_starts_after_repairs_and_fixed_work() {
    let p = replan();
    let t = right_shift(&p, None);
    assert_eq!(makespan(&p, &t), 32.0);
    let starts: Vec<f64> = t.sequence(2).iter().map(|e| e.start.expect("timed")).collect();
    assert_eq!(starts, vec![6.0, 16.0]);
}

/// Work a failure moved starts no earlier than the instant plus the transit from where it stands.
#[test]
fn moved_work_starts_after_the_transit_from_where_it_stands() {
    let p = moved();
    let t = right_shift(&p, None);
    assert_eq!(p.check(&t), Ok(()));
    let at = t.sequences.values().flatten().find(|e| e.key == p.ops[1].key).and_then(|e| e.start).expect("placed, with a start");
    assert!(at >= 8.0, "{at}");
}
