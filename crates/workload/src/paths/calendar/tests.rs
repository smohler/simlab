use super::*;
use proptest::prelude::*;

/// The defect, stated as a test. Book a long reservation late, then ask for a slot
/// EARLY: the old scalar watermark forced the early request behind the late one.
#[test]
fn an_early_request_uses_a_gap_instead_of_waiting_for_the_watermark() {
    let mut b = Busy::new(1);
    b.book(0, 1000.0, 2000.0);
    // Arrives at 10 needing 5 minutes; the node is free 10..1000.
    let (arrive, departure, idle) = b.reserve(0, 0.0, 5.0, 10.0);
    assert_eq!((arrive, departure, idle), (10.0, 15.0, 0.0));
    assert_eq!(b.free_at(0), 2000.0, "the watermark is the end of the last reservation");
}

/// A real conflict still waits — the fix must not hand out an occupied node.
#[test]
fn a_conflicting_request_waits_for_the_reservation_to_end() {
    let mut b = Busy::new(1);
    b.book(0, 0.0, 100.0);
    let (arrive, departure, idle) = b.reserve(0, 0.0, 10.0, 50.0);
    assert_eq!((arrive, departure, idle), (50.0, 110.0, 50.0));
}

/// A gap too NARROW for the duration is skipped, not squeezed into.
#[test]
fn a_gap_shorter_than_the_duration_is_skipped() {
    let mut b = Busy::new(1);
    b.book(0, 10.0, 20.0);
    b.book(0, 25.0, 40.0); // 5-minute hole at 20..25
    let (_, departure, _) = b.reserve(0, 0.0, 10.0, 0.0);
    assert_eq!(departure, 10.0, "the 0..10 hole fits");
    let (_, departure, _) = b.reserve(0, 0.0, 10.0, 20.0);
    assert_eq!(departure, 50.0, "20..25 is too narrow, so start at 40");
}

/// Sequential visits with no gaps behave exactly as the scalar did — the common
/// case must be unchanged.
#[test]
fn back_to_back_visits_match_the_scalar_watermark() {
    let mut b = Busy::new(1);
    assert_eq!(b.reserve(0, 1.0, 5.0, 10.0), (11.0, 16.0, 0.0));
    assert_eq!(b.reserve(0, 1.0, 5.0, 12.0), (13.0, 21.0, 3.0));
}

/// `book` keeps the reservation list sorted and disjoint whatever order it is fed,
/// which is the invariant `first_fit`'s single forward scan depends on.
#[test]
fn booking_out_of_order_stays_sorted_and_disjoint() {
    let mut b = Busy::new(1);
    for &(s, e) in &[(50.0, 60.0), (0.0, 10.0), (55.0, 70.0), (5.0, 8.0), (100.0, 110.0)] {
        b.book(0, s, e);
    }
    let slots = &b.booked[0];
    assert_eq!(slots, &vec![(0.0, 10.0), (50.0, 70.0), (100.0, 110.0)]);
    for w in slots.windows(2) {
        assert!(w[0].1 <= w[1].0, "overlapping reservations: {slots:?}");
    }
    assert_eq!(b.booked_minutes(0), 40.0);
    assert_eq!(b.free_at(0), 110.0);
}

/// The physical identity `tests/busyratchet.rs` asserts: no dot may wait longer
/// than the node's total booked work. Held here over an adversarial interleaving.
#[test]
fn idle_never_exceeds_the_nodes_booked_work() {
    let mut b = Busy::new(1);
    let mut worst_idle = 0.0_f64;
    for i in 0..50 {
        // Deliberately out-of-order arrivals, the pattern that ratcheted.
        let t = ((i * 37) % 50) as f64 * 10.0;
        let (_, _, idle) = b.reserve(0, 0.0, 4.0, t);
        worst_idle = worst_idle.max(idle);
    }
    assert!(
        worst_idle <= b.booked_minutes(0),
        "waited {worst_idle} for a node that only worked {}",
        b.booked_minutes(0)
    );
}

/// The three structural invariants, checked after every operation: reservations
/// sorted, reservations disjoint, and the watermark equal to the last one's end.
/// `first_fit`'s single forward scan is only correct while all three hold.
fn assert_structure(b: &Busy, node: usize) {
    let slots = &b.booked[node];
    for w in slots.windows(2) {
        prop_assert_structure(w[0].0 <= w[1].0, slots, "not sorted by start");
        prop_assert_structure(w[0].1 <= w[1].0, slots, "reservations overlap");
    }
    let expected = slots.last().map_or(0.0, |&(_, e)| e);
    prop_assert_structure(b.free_at(node) == expected, slots, "free_at != last reservation end");
}

fn prop_assert_structure(ok: bool, slots: &[(f64, f64)], what: &str) {
    assert!(ok, "{what}: {slots:?}");
}

/// A reservation may start no later than waiting for everything already booked.
///
/// 1e-9 slack, not 0: `reserve` returns `idle = start - arrive`, so `arrive + idle`
/// round-trips the subtraction and can land an ulp above `start`. The bound being
/// tested is minutes wide.
fn assert_within_ceiling(start: f64, ceiling: f64) {
    assert!(start <= ceiling + 1e-9, "started {start} past the watermark {ceiling}");
}

/// `[start, departure)` must miss every interval in `occupied`.
///
/// 1e-9 slack, not 0: `first_fit` sets the start to a reservation's exact `end`, but
/// the caller reconstructs it as `arrive + idle`, which round-trips a subtraction and
/// can land an ulp below. A real overlap is minutes wide, so this cannot hide one.
fn assert_disjoint(start: f64, departure: f64, occupied: &[(f64, f64)]) {
    for &(s, e) in occupied {
        assert!(
            start + 1e-9 >= e || departure <= s + 1e-9,
            "[{start}, {departure}) hits [{s}, {e})"
        );
    }
}

proptest! {
    /// `idle_never_exceeds_the_nodes_booked_work` generalized to a PROPERTY over
    /// arbitrary interleavings of the two writers, per CLAUDE.md's rule for layered
    /// systems — but pinning the invariant that is actually TRUE of the calendar.
    ///
    /// `idle <= booked_minutes` is NOT it, and the property test is what found that:
    /// with reservations (0,10) (11,21) (22,32) — 30 minutes of work — a 5-minute
    /// request arriving at 0 waits 32, because the two 1-minute holes are too narrow
    /// to use and are charged as wait while being nobody's work. It holds in
    /// `tests/busyratchet.rs` because visits there are contiguous, so there are no
    /// unusable holes; it is a fixture fact, not a calendar identity.
    ///
    /// The calendar identity is this: a wait can never exceed waiting for EVERYTHING
    /// booked so far to finish, i.e. `start <= max(arrive, free_at)`. Past the last
    /// reservation the node is free forever, so `first_fit`'s scan must terminate at
    /// or before the watermark. That is exactly the bound the scalar watermark
    /// violated — it made every dot pay the worst case unconditionally, which is how
    /// a dot came to wait 1966 minutes for a node that had done 1005 of work.
    #[test]
    fn a_wait_never_exceeds_the_watermark_over_arbitrary_operations(
        ops in prop::collection::vec((any::<bool>(), 0.0f64..500.0, 0.1f64..50.0), 1..60)
    ) {
        let mut b = Busy::new(1);
        for (is_book, t, dur) in ops {
            let ceiling = b.free_at(0).max(t);
            if is_book {
                b.book(0, t, t + dur);
            } else {
                let (arrive, _, idle) = b.reserve(0, 0.0, dur, t);
                assert_within_ceiling(arrive + idle, ceiling);
            }
            assert_structure(&b, 0);
        }
    }
}

proptest! {
    /// A reservation must be placed in genuinely free time: it never overlaps
    /// anything already booked, and it never starts before the dot arrives. Together
    /// with the property above this is what "first fit" means — the earliest slot
    /// that is both free and reachable.
    #[test]
    fn a_reservation_lands_in_free_time_at_or_after_arrival(
        pre in prop::collection::vec((0.0f64..300.0, 0.1f64..40.0), 0..12),
        arrive in 0.0f64..300.0,
        dur in 0.1f64..40.0,
    ) {
        let mut b = Busy::new(1);
        for (s, d) in &pre {
            b.book(0, *s, s + d);
        }
        let occupied = b.booked[0].clone();
        let (_, departure, idle) = b.reserve(0, 0.0, dur, arrive);
        // Reconstruct the start from `idle`, not from `departure - dur`: the latter
        // round-trips through the addition inside `reserve` and lands an ulp short of
        // `arrive`, which reads as a start before arrival that never happened.
        let start = arrive + idle;
        prop_assert!(idle >= 0.0, "negative wait {idle}");
        prop_assert!((departure - (start + dur)).abs() < 1e-9, "{departure} != {start} + {dur}");
        assert_disjoint(start, departure, &occupied);
    }
}

proptest! {
    /// The desync invariant task 2 landed. Deleting `DerefMut` makes
    /// `busy[node] = v` a compile error, so the watermark can no longer be moved
    /// without booking anything — that half is a compile-time guarantee and needs no
    /// test. `set_free_at` is the replacement, and it is a real runtime write, so it
    /// is what this pins: after it, `free_at` and `booked` must still agree, and
    /// `first_fit` must not hand out a slot the watermark says is taken.
    #[test]
    fn set_free_at_cannot_desync_the_watermark_from_the_calendar(
        pre in prop::collection::vec((0.0f64..300.0, 0.1f64..40.0), 0..8),
        t in 0.0f64..400.0,
        dur in 0.1f64..40.0,
    ) {
        let mut b = Busy::new(1);
        for (s, d) in &pre {
            b.book(0, *s, s + d);
        }
        b.set_free_at(0, t);
        assert_structure(&b, 0);
        prop_assert_eq!(b.free_at(0), t, "set_free_at must set the watermark it was given");
        prop_assert_eq!(b.booked_minutes(0), t, "the synthetic [0, t) IS the booked work");
        // Anything asking to start before t must be pushed to t, not handed the slot.
        prop_assert!(b.first_fit(0, 0.0, dur) >= t, "first_fit ignored the watermark");
    }
}

/// KNOWN CEILING, pinned as intended behavior rather than left ambiguous.
/// `first_fit` takes the EARLIEST slot wide enough, not the best-fitting one, so a
/// long reservation can consume a wide early gap that a later short one would have
/// fit into exactly — the short one then waits. This test constructs that case: a
/// 30-minute request takes the 0..100 hole and a subsequent 5-minute request arriving
/// at 0 lands at 30 rather than in the 5-minute hole at 100..105 it fits perfectly.
///
/// Best fit is NOT worth it here. It costs a full scan plus a width comparison per
/// visit on the hottest path in the simulator (`capacity::find_earliest_fit` already
/// ranks first at 73% inclusive), and it buys nothing physical: a real dot cannot be
/// held back to keep a hole open for a request that has not arrived yet. If a future
/// workload makes fragmentation matter, this is the test to change, and the header of
/// `calendar.rs` is where to say so.
#[test]
fn first_fit_is_first_not_best_and_that_is_deliberate() {
    let mut b = Busy::new(1);
    b.book(0, 100.0, 105.0);
    b.book(0, 200.0, 210.0);
    let (_, departure, _) = b.reserve(0, 0.0, 30.0, 0.0);
    assert_eq!(departure, 30.0, "the long request takes the wide early hole");
    let (_, departure, idle) = b.reserve(0, 0.0, 5.0, 0.0);
    assert_eq!(departure, 35.0, "the short request follows it instead of using 100..105");
    assert_eq!(idle, 30.0, "so it waits 30 minutes for a hole it fits exactly");
}
