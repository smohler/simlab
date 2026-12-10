//! The same-instant order (ENGINE_PLAN 1.2): within one instant, `Up`, then `Arrive`, then
//! `Join`, then `Timer`, each group in push order; and the clock never runs backwards.

use super::job;
use crate::engine::core::{Events, Kind};

fn join(exp: usize) -> Kind {
    Kind::Join { job: job(exp), node: 0, minutes: 1.0 }
}

/// Everything due by `t`, as (time, kind).
fn drain(ev: &mut Events, t: f64) -> Vec<(f64, Kind)> {
    std::iter::from_fn(|| ev.pop_due(t)).map(|e| (e.time, e.kind)).collect()
}

#[test]
fn one_instant_applies_up_arrive_join_timer_each_in_push_order() {
    let mut ev = Events::default();
    ev.push(5.0, Kind::Timer);
    ev.push(5.0, join(1));
    ev.push(5.0, Kind::Arrive(7));
    ev.push(5.0, Kind::Up(3));
    ev.push(3.0, Kind::Arrive(9));
    ev.push(5.0, join(2));
    ev.push(5.0, Kind::Arrive(8));
    let want = vec![
        (3.0, Kind::Arrive(9)),
        (5.0, Kind::Up(3)),
        (5.0, Kind::Arrive(7)),
        (5.0, Kind::Arrive(8)),
        (5.0, join(1)),
        (5.0, join(2)),
        (5.0, Kind::Timer),
    ];
    assert_eq!(drain(&mut ev, f64::INFINITY), want);
}

/// A zero-transit join pushed while the instant is being applied lands in that instant, after
/// whatever of an earlier group is still due, and before anything later.
#[test]
fn an_event_pushed_during_an_instant_lands_in_that_instant() {
    let mut ev = Events::default();
    ev.push(5.0, Kind::Arrive(1));
    ev.push(6.0, Kind::Up(0));
    assert_eq!(ev.pop_due(5.0).map(|e| e.kind), Some(Kind::Arrive(1)));
    ev.push(5.0, join(1));
    ev.push(5.0, Kind::Up(2));
    assert_eq!(drain(&mut ev, 5.0), vec![(5.0, Kind::Up(2)), (5.0, join(1))]);
    assert_eq!(ev.peek_time(), Some(6.0), "the next instant is untouched");
}

/// `-0.0` and `0.0` are one instant: the order decides, not the sign bit.
#[test]
fn negative_zero_is_the_same_instant_as_zero() {
    let mut ev = Events::default();
    ev.push(0.0, Kind::Timer);
    ev.push(-0.0, Kind::Up(4));
    let got = drain(&mut ev, 0.0);
    assert_eq!(got.iter().map(|(_, k)| k.clone()).collect::<Vec<_>>(), vec![Kind::Up(4), Kind::Timer]);
    assert!(got.iter().all(|(t, _)| t.to_bits() == 0.0_f64.to_bits()));
}

#[test]
fn nothing_after_the_horizon_is_popped() {
    let mut ev = Events::default();
    ev.push(2.0, Kind::Timer);
    assert!(ev.pop_due(1.999).is_none());
    assert_eq!(ev.len(), 1);
    assert!(ev.pop_due(2.0).is_some());
    assert!(ev.is_empty() && ev.pop_due(f64::INFINITY).is_none());
}

#[test]
#[should_panic(expected = "behind the clock")]
fn an_event_behind_the_clock_panics() {
    let mut ev = Events::default();
    ev.push(5.0, Kind::Timer);
    ev.pop_due(5.0);
    ev.push(4.0, Kind::Up(0));
}

/// A device completion moves the clock without popping anything here: `advance` raises the floor
/// with it, so a push behind a completion's instant panics too (5a1 reviewer's item).
#[test]
#[should_panic(expected = "behind the clock")]
fn an_event_behind_a_completion_the_clock_moved_to_panics() {
    let mut ev = Events::default();
    ev.push(2.0, Kind::Timer);
    ev.pop_due(2.0);
    ev.advance(10.0);
    ev.advance(7.0);
    ev.push(9.0, Kind::Up(0));
}
