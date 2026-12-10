//! Readiness from deps and Q8's converging group (ENGINE_PLAN 3.1): a step is released when its
//! LAST dependency completes, never before; a group joins at that instant plus its plates'
//! longest transit; every early plate's wait for its siblings is its sync wait.

use super::{plan, step, LONG, MULTI, SINGLE};
use crate::engine::core::{Arrived, Next, Ready, Track};

const STORE: usize = 0;
const A: usize = 5;
const B: usize = 6;
const X: usize = 7;

/// Plates 0 and 1 each through their own Single step, then together into a Multi step.
fn converging() -> Track {
    let steps = vec![step(SINGLE, &[0], &[], 4.0), step(SINGLE, &[1], &[], 4.0), step(MULTI, &[0, 1], &[0, 1], 6.0)];
    Track::new(plan(steps, 2, &[]), vec![STORE, STORE])
}

fn ready(next: &[Next]) -> &Ready {
    match next {
        [Next::Step(r)] => r,
        other => panic!("one released step, got {other:?}"),
    }
}

#[test]
fn a_converging_group_is_released_at_its_last_dependency_and_joins_at_the_longest_transit() {
    let mut t = converging();
    assert_eq!(ready(&t.retrieved(0, 0.0)).step, 0);
    assert_eq!(ready(&t.retrieved(1, 2.0)).step, 1);
    assert_eq!(t.completed(0, Some(0), A, 10.0), vec![], "half the group: nothing is routed, nothing holds a place");
    let r = ready(&t.completed(1, Some(1), B, 25.0)).clone();
    let plates = vec![Arrived { plate: 0, origin: A, free_since: 10.0 }, Arrived { plate: 1, origin: B, free_since: 25.0 }];
    assert_eq!(r, Ready { step: 2, at: 25.0, plates, release: f64::NEG_INFINITY });
    assert_eq!(r.sync_waits(), vec![(0, 15.0), (1, 0.0)], "plate 0 waited 15 minutes for plate 1");
    let transit = |from: usize| if from == A { 5.0 } else { 2.0 };
    assert_eq!(r.join_at(transit), 30.0, "25 + the longer leg (5), not plate 0's own 10 + 5");
}

/// The group's completion finishes both plates where the group was served.
#[test]
fn a_finished_plate_returns_from_where_it_was_last_served() {
    let mut t = converging();
    t.retrieved(0, 0.0);
    t.retrieved(1, 0.0);
    t.completed(0, Some(0), A, 10.0);
    t.completed(1, Some(1), B, 12.0);
    let ends = t.completed(2, None, X, 40.0);
    assert_eq!(ends, vec![Next::Return { plate: 0, origin: X, at: 40.0 }, Next::Return { plate: 1, origin: X, at: 40.0 }]);
    assert!(t.finished());
    t.returned(0);
    t.returned(1);
    assert_eq!(crate::paths::work::work_remaining(&t.plan, &t.work), 0.0);
}

/// A Single step over two plates after a Single step over the same two: released when BOTH
/// plates are done with the first, at the second one's finish.
#[test]
fn a_single_step_over_two_plates_waits_for_both() {
    let steps = vec![step(SINGLE, &[0, 1], &[], 3.0), step(LONG, &[0, 1], &[0], 30.0)];
    let mut t = Track::new(plan(steps, 2, &[]), vec![STORE, STORE]);
    t.retrieved(0, 0.0);
    assert_eq!(t.retrieved(1, 1.0).len(), 1, "step 0 needs both plates out of storage");
    assert_eq!(t.completed(0, Some(0), A, 10.0), vec![]);
    let r = ready(&t.completed(0, Some(1), B, 20.0)).clone();
    assert_eq!((r.step, r.at, r.sync_waits()), (1, 20.0, vec![(0, 10.0), (1, 0.0)]));
}

/// Two steps naming one plate with no dep between them: the plate meets them in order, so the
/// second is not released while the plate is in the first.
#[test]
fn a_plate_is_in_one_step_at_a_time() {
    let steps = vec![step(SINGLE, &[0], &[], 3.0), step(LONG, &[0], &[], 30.0)];
    let mut t = Track::new(plan(steps, 1, &[]), vec![STORE]);
    assert_eq!(ready(&t.retrieved(0, 0.0)).step, 0);
    assert_eq!(ready(&t.completed(0, Some(0), A, 3.0)).step, 1);
}

/// A plate the plan discards is disposed of after its last step, and its planned return
/// leaves the remaining work then, since it is never served.
#[test]
fn a_discarded_plate_is_trashed_after_its_last_step() {
    let steps = vec![step(SINGLE, &[0, 1], &[], 3.0)];
    let mut t = Track::new(plan(steps, 2, &[1]), vec![STORE, STORE]);
    t.retrieved(0, 0.0);
    t.retrieved(1, 0.0);
    assert_eq!(t.completed(0, Some(1), B, 3.0), vec![Next::Trash { plate: 1, origin: B, at: 3.0 }]);
    assert_eq!(t.completed(0, Some(0), A, 6.0), vec![Next::Return { plate: 0, origin: A, at: 6.0 }]);
    t.returned(0);
    assert_eq!(crate::paths::work::work_remaining(&t.plan, &t.work), 0.0);
}
