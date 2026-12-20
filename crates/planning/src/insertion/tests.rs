//! The insertion repair on days small enough to work out by hand.
//!
//! Nodes 1 (A) and 2 (B) are two instruments of one type on one bench (transit 1 minute; node 0
//! is a storage node no operation here uses). At minute 10 A fails, its repair due at minute 70.
//! X (experiment 0, 20 minutes on A or B) was planned on A at 10 and stands at A's door. B's plan:
//! Y1 (experiment 1, 10 minutes) at 10, then an idle gap, then Y2 (experiment 2, 10 minutes) at 40.
//! The weights are 1/40, 1/60 and 1/100.
//!
//! X's candidates, projected (B free from 10; X reaches B at 10 + 1 = 11):
//! - on A, after its repair: starts 70, ends 90; cost 90/40 = 2.25;
//! - on B before Y1: starts 11, ends 31; Y1 pushed from 10 to 31 (21), the push to Y2 absorbed by
//!   the 20-minute gap but for 1; cost 31/40 + 21/60 + 1/100 = 1.135;
//! - on B between Y1 and Y2: starts 20 (Y1 ends 20), ends 40, which is when Y2 starts: no push;
//!   cost 40/40 = 1.0, the least;
//! - on B after Y2: starts 50, ends 70; cost 70/40 = 1.75.
//!
//! So X goes to B, between Y1 and Y2, at minute 20. With a repair due at 15 instead, staying on A
//! costs (15 + 20)/40 = 0.875, less than 1.0: X stays on A.

use super::*;
use crate::problem::{After, Op};
use crate::timetable::Visit;

fn key(exp: usize, step: u16) -> Key {
    Key { exp, step, visit: Visit::Process, plate: Some(0) }
}

fn op(exp: usize, step: u16, minutes: f64, status: Status) -> Op {
    Op { key: key(exp, step), on: vec![(1, minutes), (2, minutes)], release: 0.0, after: Vec::new(), home: None, status }
}

const X: usize = 0;

/// The day at minute 10, A down until `repair`.
fn problem(repair: f64) -> Problem {
    let ops = vec![op(0, 0, 20.0, Status::At(1)), op(1, 0, 10.0, Status::Open), op(2, 0, 10.0, Status::Open)];
    Problem { now: 10.0, benches: vec![0, 0, 0], within: 1.0, between: 10.0, ops, down: [(1, repair)].into() }
}

fn plan(p: &Problem) -> Timetable {
    let mut t = Timetable::new("hand");
    t.push(1, p.ops[X].key, Some(10.0));
    t.push(2, p.ops[1].key, Some(10.0));
    t.push(2, p.ops[2].key, Some(40.0));
    t
}

/// Experiments 0 to 2's weights; any other's, 1/100.
fn weight(exp: usize) -> f64 {
    [1.0 / 40.0, 1.0 / 60.0, 1.0 / 100.0].get(exp).copied().unwrap_or(0.01)
}

fn repaired(p: &Problem) -> Timetable {
    Insertion { failed: vec![1], weight: &weight }.plan(p, Some(&plan(p)), Budget { seconds: 0.0 })
}

fn order(t: &Timetable, n: usize) -> Vec<(Key, Option<f64>)> {
    t.sequence(n).iter().map(|e| (e.key, e.start)).collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn each_place_costs_what_the_projection_says() {
    let p = problem(70.0);
    let mut r = Repair::new(&p, plan(&p), &weight);
    assert_eq!(r.displace(1), vec![X], "precondition: X is A's displaced work");
    let line = r.line(2);
    let x = Entry { alpha: r.ready(X, 2), minutes: 20.0, weight: weight(0) };
    assert!(close(x.alpha, 11.0) && close(r.ready(X, 1), 10.0));
    let costs: Vec<f64> = (0..=2).map(|k| line.cost(k, &x).cost).collect();
    for (got, want) in costs.iter().zip([31.0 / 40.0 + 21.0 / 60.0 + 1.0 / 100.0, 1.0, 70.0 / 40.0]) {
        assert!(close(*got, want), "{costs:?}");
    }
    let stay = r.line(1).cost(0, &Entry { alpha: r.ready(X, 1), ..x });
    assert!(close(stay.start, 70.0) && close(stay.cost, 2.25), "{stay:?}");
}

#[test]
fn the_displaced_entry_moves_to_the_other_instrument_into_its_idle_gap() {
    let p = problem(70.0);
    let t = repaired(&p);
    assert!(t.sequence(1).is_empty(), "{t:?}");
    assert_eq!(order(&t, 2), vec![(p.ops[1].key, Some(10.0)), (p.ops[X].key, Some(20.0)), (p.ops[2].key, Some(40.0))]);
    assert_eq!(p.check(&t), Ok(()));
}

#[test]
fn a_short_repair_keeps_it_on_its_own_instrument() {
    let p = problem(15.0);
    let t = repaired(&p);
    assert_eq!(order(&t, 1), vec![(p.ops[X].key, Some(15.0))]);
    assert_eq!(order(&t, 2), order(&plan(&p), 2), "nothing else moved");
}

/// X (experiment 0) follows Z, its step before, on node 3; node 3 serves W (experiment 1) before
/// Z, and W follows Y1. So Y1 comes before X, through W and Z. Z's planned end (5) is past, so X
/// reaches B at 11; Y1 weighs 1/1000. Before Y1 would cost 31/40 + 21/1000 + 1/100 = 0.806, less
/// than between Y1 and Y2 (1.0), but B would then wait for X, which waits for Z, W and Y1, which B
/// serves after X: the day would never end. That place is no candidate: X goes between Y1 and Y2.
#[test]
fn it_is_never_placed_where_the_plan_would_wait_on_itself() {
    let mut p = problem(70.0);
    let on3 = |exp: usize, step: u16, after: usize| Op { key: key(exp, step), on: vec![(3, 5.0)], release: 0.0, after: vec![After { op: after, travel: true }], home: None, status: Status::Open };
    p.benches.push(0);
    p.ops.push(on3(1, 1, 1)); // 3: W, after Y1
    p.ops.push(Op { after: Vec::new(), ..on3(0, 0, 0) }); // 4: Z
    p.ops[X] = Op { key: key(0, 1), status: Status::Open, after: vec![After { op: 4, travel: true }], ..p.ops[X].clone() };
    let mut t = plan(&p);
    [(3, 0.0), (4, 0.0)].iter().for_each(|&(o, s)| t.push(3, p.ops[o].key, Some(s)));
    let w = |exp: usize| [1.0 / 40.0, 1.0 / 1000.0, 1.0 / 100.0][exp];
    let r = Insertion { failed: vec![1], weight: &w }.plan(&p, Some(&t), Budget { seconds: 0.0 });
    let on_b: Vec<Key> = r.sequence(2).iter().map(|e| e.key).collect();
    assert_eq!(on_b, vec![p.ops[1].key, p.ops[X].key, p.ops[2].key], "{r:?}");
    assert_eq!(p.check(&untimed(&r)), Ok(()));
}

/// `t` with no planned starts: `Problem::check` then asks all but the times.
fn untimed(t: &Timetable) -> Timetable {
    let mut t = t.clone();
    t.sequences.values_mut().flatten().for_each(|e| e.start = None);
    t
}

/// Started work, storage visits and other instruments' entries are never moved.
#[test]
fn only_the_failed_instruments_work_not_started_moves() {
    let mut p = problem(70.0);
    p.ops.push(Op { key: Key { exp: 3, step: 0, visit: Visit::Retrieve, plate: Some(0) }, ..op(3, 0, 5.0, Status::Open) });
    p.ops.push(Op { key: key(4, 0), ..op(4, 0, 10.0, Status::Fixed { node: 1, start: 0.0, end: 10.0 }) });
    let mut t = plan(&p);
    t.sequences.get_mut(&1).expect("A").splice(0..0, [Planned { key: p.ops[4].key, start: Some(0.0) }, Planned { key: p.ops[3].key, start: Some(5.0) }]);
    let r = Insertion { failed: vec![1], weight: &weight }.plan(&p, Some(&t), Budget { seconds: 0.0 });
    let on_a: Vec<Key> = r.sequence(1).iter().map(|e| e.key).collect();
    assert_eq!(on_a, vec![p.ops[4].key, p.ops[3].key]);
    assert_eq!(r.sequence(2).len(), 3);
}
