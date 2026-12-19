//! `Problem::check` on a day small enough to work out by hand.
//!
//! Nodes: 0 storage (bench 0), 1 and 2 single-plate instruments (bench 0 and bench 1), 3 storage
//! (bench 1); transit 1 minute within a bench, 10 across. One experiment, two plates. Step 0
//! names plate 0 (5 minutes on 1 or 2); step 1 names both (4 minutes each, per plate). So the
//! step-1 operation of plate 1 follows plate 0's step 0 (the sync: step 1 is released for both
//! plates at once), with no transit, and plate 1's retrieval, with the transit from storage.
//!
//! The valid day: r0 0-2 and r1 2-4 on node 0; a (step 0, plate 0) on 1 at 2+1 = 3-8; b0 on 1 at
//! 8-12; b1 on 2 at max(8, 4+10) = 14-18; ret0 on 0 at 12+1 = 13-14; ret1 on 0 at 18+10 = 28-29.

use super::*;

fn key(step: u16, visit: Visit, plate: u16) -> Key {
    Key { exp: 0, step, visit, plate: Some(plate) }
}

fn op(key: Key, on: &[(usize, f64)], after: &[(usize, bool)], home: Option<usize>) -> Op {
    let after = after.iter().map(|&(op, travel)| After { op, travel }).collect();
    Op { key, on: on.to_vec(), release: 0.0, after, home, status: Status::Open }
}

const R0: usize = 0;
const R1: usize = 1;
const A: usize = 2;
const B0: usize = 3;
const B1: usize = 4;
const RET0: usize = 5;
const RET1: usize = 6;

fn problem() -> Problem {
    let (store, inst) = ([(0, 2.0), (3, 2.0)], |m: f64| [(1, m), (2, m)]);
    let ret = [(0, 1.0), (3, 1.0)];
    let ops = vec![
        op(key(0, Visit::Retrieve, 0), &store, &[], None),
        op(key(0, Visit::Retrieve, 1), &store, &[], None),
        op(key(0, Visit::Process, 0), &inst(5.0), &[(R0, true)], None),
        op(key(1, Visit::Process, 0), &inst(4.0), &[(A, true), (R1, false)], None),
        op(key(1, Visit::Process, 1), &inst(4.0), &[(R1, true), (A, false)], None),
        op(key(1, Visit::Return, 0), &ret, &[(B0, true)], Some(R0)),
        op(key(1, Visit::Return, 1), &ret, &[(B1, true)], Some(R1)),
    ];
    Problem { now: 0.0, benches: vec![0, 0, 1, 1], within: 1.0, between: 10.0, ops, down: Default::default() }
}

fn day(p: &Problem, places: &[(usize, usize, f64)]) -> Timetable {
    let mut t = Timetable::new("hand");
    places.iter().for_each(|&(n, i, s)| t.push(n, p.ops[i].key, Some(s)));
    t
}

const VALID: [(usize, usize, f64); 7] = [(0, R0, 0.0), (0, R1, 2.0), (1, A, 3.0), (1, B0, 8.0), (2, B1, 14.0), (0, RET0, 13.0), (0, RET1, 28.0)];

fn with(changed: &[(usize, usize, f64)]) -> Vec<(usize, usize, f64)> {
    let mut v: Vec<_> = VALID.iter().filter(|(_, i, _)| !changed.iter().any(|c| c.1 == *i)).copied().collect();
    v.extend_from_slice(changed);
    v
}

#[test]
fn the_hand_worked_day_satisfies_its_problem() {
    let p = problem();
    assert_eq!(p.check(&day(&p, &VALID)), Ok(()));
}

#[test]
fn transit_is_none_on_one_instrument_within_on_a_bench_between_across() {
    let p = problem();
    assert_eq!((p.transit(1, 1), p.transit(0, 1), p.transit(1, 2)), (0.0, 1.0, 10.0));
}

#[test]
fn a_start_before_the_plates_transit_is_early() {
    let p = problem();
    let err = p.check(&day(&p, &with(&[(2, B1, 13.0)]))).expect_err("13 < 4 + 10");
    assert!(matches!(err, Violation::Early { earliest, .. } if earliest == 14.0), "{err}");
}

/// Without the sync edge, b1 before a on node 1 looks fine (b1 needs only plate 1, retrieved
/// at 4); in execution step 1 is not released until a is done, and node 1 waits for b1 first.
#[test]
fn an_order_that_ignores_the_sync_is_a_cycle() {
    let p = problem();
    let mut t = Timetable::new("hand");
    [(0, R0), (0, R1), (1, B1), (1, A), (1, B0), (0, RET0), (0, RET1)].iter().for_each(|&(n, i)| t.push(n, p.ops[i].key, None));
    assert!(matches!(p.check(&t), Err(Violation::Cycle(_))));
    let mut unsynced = p.clone();
    unsynced.ops[B1].after.retain(|a| a.op != A);
    assert_eq!(unsynced.check(&t), Ok(()), "precondition: the cycle is the sync edge's");
}

#[test]
fn an_order_without_starts_is_checked_for_order_only() {
    let p = problem();
    let mut t = day(&p, &VALID);
    t.sequences.values_mut().flatten().for_each(|e| e.start = None);
    assert_eq!(p.check(&t), Ok(()));
}

#[test]
fn two_entries_on_one_instrument_may_not_overlap() {
    let p = problem();
    let err = p.check(&day(&p, &with(&[(1, B0, 7.0)]))).expect_err("a runs to 8");
    assert!(matches!(err, Violation::Early { earliest, .. } if earliest == 8.0), "{err}");
}

#[test]
fn placement_is_checked_entry_by_entry() {
    let p = problem();
    assert_eq!(p.check(&day(&p, &with(&[(0, A, 3.0)]))), Err(Violation::Ineligible { key: p.ops[A].key, node: 0 }));
    assert_eq!(p.check(&day(&p, &with(&[(3, RET0, 13.0)]))), Err(Violation::Home { key: p.ops[RET0].key, node: 3, home: 0 }));
    let short: Vec<_> = VALID.iter().filter(|v| v.1 != RET1).copied().collect();
    assert_eq!(p.check(&day(&p, &short)), Err(Violation::Missing(p.ops[RET1].key)));
    let mut twice = day(&p, &VALID);
    twice.push(1, p.ops[A].key, Some(40.0));
    assert_eq!(p.check(&twice), Err(Violation::Twice(p.ops[A].key)));
}

#[test]
fn a_park_is_passed_over_and_anything_else_unknown_is_refused() {
    let p = problem();
    let mut t = day(&p, &VALID);
    t.push(0, key(1, Visit::Park, 0), Some(50.0));
    assert_eq!(p.check(&t), Ok(()));
    t.push(1, key(7, Visit::Process, 0), Some(60.0));
    assert_eq!(p.check(&t), Err(Violation::Unknown(key(7, Visit::Process, 0))));
}

/// The rest of the day at minute 9: both retrievals and a are done, b0 runs on 1 to 12, b1 is
/// bound to 2, and node 2 is down until 20. b1 then starts at 20, ret1 at 24 + 10 = 34.
#[test]
fn a_replan_keeps_the_fixed_the_bound_and_the_repair() {
    let mut p = problem();
    p.now = 9.0;
    [(R0, 0, 0.0, 2.0), (R1, 0, 2.0, 4.0), (A, 1, 3.0, 8.0), (B0, 1, 8.0, 12.0)].iter().for_each(|&(i, n, s, e)| p.fix(i, n, s, e));
    p.bind(B1, 2);
    p.down.insert(2, 20.0);
    let rest = |b1: (usize, f64), ret1: f64| day(&p, &[(b1.0, B1, b1.1), (0, RET0, 13.0), (0, RET1, ret1)]);
    assert_eq!(p.check(&rest((2, 20.0), 34.0)), Ok(()));
    assert!(matches!(p.check(&rest((2, 14.0), 28.0)), Err(Violation::Early { earliest, .. }) if earliest == 20.0));
    assert_eq!(p.check(&rest((1, 12.0), 17.0)), Err(Violation::Ineligible { key: p.ops[B1].key, node: 1 }));
    assert_eq!(p.free_from(1), 12.0);
}

/// At minute 9 a failure has left b1's plate at node 0 (bench 0): on node 2 (bench 1) it starts
/// no earlier than 9 + 10 = 19, later than its predecessors allow (14).
#[test]
fn an_operation_a_failure_moved_starts_after_the_transit_from_where_it_stands() {
    let mut p = problem();
    p.now = 9.0;
    [(R0, 0, 0.0, 2.0), (R1, 0, 2.0, 4.0), (A, 1, 3.0, 8.0), (B0, 1, 8.0, 12.0)].iter().for_each(|&(i, n, s, e)| p.fix(i, n, s, e));
    p.ops[B1].status = Status::At(0);
    let rest = |b1: f64| day(&p, &[(2, B1, b1), (0, RET0, 13.0), (0, RET1, b1 + 14.0)]);
    assert_eq!(p.check(&rest(19.0)), Ok(()));
    assert!(matches!(p.check(&rest(18.0)), Err(Violation::Early { earliest, .. }) if earliest == 19.0));
}

/// Each violation names its entry and what it broke, fit to print.
#[test]
fn every_violation_reads_as_a_sentence() {
    let k = key(1, Visit::Process, 0);
    let said = [
        (Violation::Unknown(k), "is no operation"),
        (Violation::Twice(k), "placed twice"),
        (Violation::Missing(k), "not placed"),
        (Violation::Ineligible { key: k, node: 4 }, "may not run on node 4"),
        (Violation::Home { key: k, node: 3, home: 0 }, "away from its storage node 0"),
        (Violation::Cycle(k), "form a cycle"),
        (Violation::Early { key: k, start: 1.0, earliest: 2.0, why: "its release" }, "starts at 1 before its release at 2"),
    ];
    for (v, words) in said {
        let text = v.to_string();
        assert!(text.contains(words) && text.contains("Process"), "{text}");
    }
}

#[test]
fn a_problem_round_trips_through_json() {
    let mut p = problem();
    p.fix(R0, 0, 0.0, 2.0);
    p.bind(A, 2);
    let back: Problem = serde_json::from_str(&serde_json::to_string(&p).expect("plain data")).expect("reads back");
    assert_eq!(back, p);
}

/// The valid day's ends: plate 1's return ends last, at 28 + 1 = 29.
#[test]
fn a_valid_day_ends_when_its_last_entry_does() {
    let p = problem();
    assert_eq!(p.planned_ends(&day(&p, &VALID)).map(|e| e.into_iter().collect::<Vec<_>>()), Some(vec![(0, 29.0)]));
}

/// A plan that breaks the problem, or names no start, says nothing of when the day ends.
#[test]
fn a_plan_that_breaks_its_problem_or_has_no_starts_has_no_ends() {
    let p = problem();
    assert_eq!(p.planned_ends(&day(&p, &with(&[(2, B1, 13.0)]))), None);
    let mut untimed = Timetable::new("hand");
    VALID.iter().for_each(|&(n, i, _)| untimed.push(n, p.ops[i].key, None));
    assert_eq!(p.check(&untimed), Ok(()), "precondition: the order is valid");
    assert_eq!(p.planned_ends(&untimed), None);
}
