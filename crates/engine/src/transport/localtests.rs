//! `Local` against the function it replaces, on two calendars driven in lockstep.
//!
//! Comparing single calls would miss the failure that matters: `submit` reserves,
//! so a divergence shows up in the NEXT call's wait, not in its own return value.
//! Both sides therefore keep their own `Busy` and are compared after every step.

use super::*;
use crate::transport::settle;


const NODES: usize = 5;

/// 20 (node, transit, duration, earliest_start) tuples. `(i * 13) % 47` walks the
/// arrival times out of order on purpose: that is what puts a dot earlier than an
/// already-booked interval, which is the one case a watermark could not represent
/// and `first_fit` exists for. Also covers repeat use of one node and a
/// zero-length visit (`i == 7`).
fn cases() -> Vec<Operation> {
    (0..20)
        .map(|i: usize| Operation {
            node: i % NODES,
            // An origin the hop is consistent with: `from == node` exactly when nothing moved.
            from: if i.is_multiple_of(3) { i % NODES } else { (i + 1) % NODES },
            transit: (i % 3) as f64 * 1.5,
            duration: if i == 7 { 0.0 } else { 10.0 + (i % 4) as f64 * 7.0 },
            earliest_start: ((i * 13) % 47) as f64,
            experiment: 0,
            measuring: false,
        })
        .collect()
}

#[test]
fn settle_is_the_visit_function_it_replaces() {
    let (mut ported, mut original) = (Busy::new(NODES), Busy::new(NODES));
    for (i, op) in cases().into_iter().enumerate() {
        let got = settle(&mut Local::new(&mut ported), op).as_tuple();
        let want = original.reserve(op.node, op.transit, op.duration, op.earliest_start);
        assert_eq!(got, want, "case {i}: {op:?}");
    }
}

#[test]
fn peek_is_the_passive_visit_function_it_replaces() {
    let (mut ported, mut original) = (Busy::new(NODES), Busy::new(NODES));
    for (i, op) in cases().into_iter().enumerate() {
        // Interleave a reservation, so peek is asked about an occupied calendar
        // rather than an empty one — where every implementation agrees.
        settle(&mut Local::new(&mut ported), op);
        original.reserve(op.node, op.transit, op.duration, op.earliest_start);
        let got = Local::new(&mut ported).peek(op).as_tuple();
        let want = original.peek(op.node, op.transit, op.duration, op.earliest_start);
        assert_eq!(got, want, "case {i}: {op:?}");
    }
}

#[test]
fn peek_reserves_nothing() {
    let mut busy = Busy::new(NODES);
    let op = Operation {
        node: 2, from: 1, transit: 1.0, duration: 30.0, earliest_start: 5.0, experiment: 0,
        measuring: false,
    };
    Local::new(&mut busy).peek(op);
    assert_eq!(busy.booked_minutes(2), 0.0);
    settle(&mut Local::new(&mut busy), op);
    assert_eq!(busy.booked_minutes(2), 30.0);
}

fn timed(node: usize, earliest_start: f64, duration: f64) -> Operation {
    Operation { node, from: node, transit: 0.0, duration, earliest_start, experiment: 0, measuring: false }
}

fn departure(settled: Settled) -> f64 {
    match settled {
        Settled::Done(done) => done.departure,
        Settled::Refused(why) => panic!("Local never refuses: {why}"),
    }
}

/// `next_completion_by` (rebuild slice 0) pops in `(departure, ticket)` order: not in
/// submission order, and on a tie in submission order.
#[test]
fn next_completion_by_answers_in_departure_then_ticket_order() {
    let mut busy = Busy::new(NODES);
    let mut local = Local::new(&mut busy);
    let late = local.submit(timed(0, 0.0, 30.0));
    let tie_a = local.submit(timed(1, 0.0, 10.0));
    let tie_b = local.submit(timed(2, 5.0, 5.0));
    let order: Vec<(Ticket, f64)> = std::iter::from_fn(|| local.next_completion_by(f64::INFINITY))
        .map(|(t, s)| (t, departure(s)))
        .collect();
    assert_eq!(order, vec![(tie_a, 10.0), (tie_b, 10.0), (late, 30.0)]);
}

/// Inclusive horizon; past it nothing is popped and nothing is lost.
#[test]
fn next_completion_by_keeps_what_departs_after_the_horizon() {
    let mut busy = Busy::new(NODES);
    let mut local = Local::new(&mut busy);
    let ticket = local.submit(timed(0, 10.0, 20.0));
    assert!(local.next_completion_by(29.9).is_none(), "popped a departure of 30 by 29.9");
    assert_eq!(local.next_completion_by(30.0).map(|(t, s)| (t, departure(s))), Some((ticket, 30.0)));
    assert!(local.next_completion_by(f64::INFINITY).is_none(), "an empty heap answered");
}
