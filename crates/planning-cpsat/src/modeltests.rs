use super::*;
use crate::eval;

/// Two jobs of 3 and 5 on one machine, the second free to go either side of the first; minimise
/// the makespan. Started the long way round: the 5 first, the 3 after it.
fn two_jobs() -> (Model, i32) {
    let mut m = Model::default();
    let (s1, e1) = (m.var(0, 100, 5), m.var(0, 100, 8));
    let (s2, e2) = (m.var(0, 100, 0), m.var(0, 100, 5));
    let a = m.interval(s1, 3, e1, None);
    let b = m.interval(s2, 5, e2, None);
    m.no_overlap(vec![a, b]);
    let cmax = m.var(0, 100, 8);
    m.max_of(cmax, &[Lin::var(e1), Lin::var(e2)]);
    m.minimize(vec![cmax]);
    (m, cmax)
}

#[test]
fn the_starting_solution_is_complete_and_feasible() {
    let (m, cmax) = two_jobs();
    assert_eq!(m.hint_of(cmax), 8);
    let p = m.finish();
    let hint = p.solution_hint.clone().expect("a hint");
    assert_eq!(hint.vars, (0..p.variables.len() as i32).collect::<Vec<_>>());
    assert_eq!(eval::check(&p, &hint.values), Ok(()));
    assert_eq!(eval::objective(&p, &hint.values), 8);
}

#[test]
fn an_overlap_is_seen_as_broken() {
    let (m, _) = two_jobs();
    let p = m.finish();
    assert!(eval::check(&p, &[0, 3, 1, 6, 6]).is_err());
}

#[test]
fn nonzero_iff_pins_the_literal_both_ways() {
    let mut m = Model::default();
    let (x, y, l) = (m.var(0, 5, 2), m.var(0, 5, 2), m.boolean(false));
    m.nonzero_iff(l, &Lin::var(x).minus(&Lin::var(y)));
    let p = m.finish();
    assert_eq!(eval::check(&p, &[2, 2, 0]), Ok(()));
    assert_eq!(eval::check(&p, &[2, 3, 1]), Ok(()));
    assert!(eval::check(&p, &[2, 2, 1]).is_err());
    assert!(eval::check(&p, &[2, 3, 0]).is_err());
}

/// CP-SAT itself, on the same two jobs: makespan 8 whichever way round, proven optimal.
#[cfg(feature = "cpsat")]
#[test]
fn cp_sat_solves_a_hand_written_model() {
    use crate::solve::{Search, solve};
    let (m, cmax) = two_jobs();
    let p = m.finish();
    let r = solve(&p, &Search { work: 5.0, seed: 0, workers: 1, presolve: true });
    assert_eq!(r.status, crate::proto::OPTIMAL);
    assert_eq!(r.solution[cmax as usize], 8);
    assert_eq!(eval::check(&p, &r.solution), Ok(()));
}
