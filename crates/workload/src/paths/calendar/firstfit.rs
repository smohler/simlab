//! `first_fit`'s binary-search skip (rebuild slice 0) against the loop it replaced.
//!
//! The change is a performance change only, so the claim is equality, and the
//! reference is the old body verbatim: a forward scan from index 0. Both are asked
//! about the same calendar after every write, including zero-length and touching
//! reservations, `set_free_at`, and queries before, inside and after every slot.

use super::*;
use proptest::prelude::*;

/// The pre-slice-0 `first_fit`, verbatim: scan every reservation from index 0.
fn scan_from_zero(slots: &[(f64, f64)], earliest: f64, dur: f64) -> f64 {
    let mut t = earliest;
    for &(start, end) in slots {
        if end <= t {
            continue;
        }
        if start >= t + dur {
            break;
        }
        t = end;
    }
    t
}

/// One write: `book` (possibly zero-length, possibly touching), or `set_free_at`.
fn apply(b: &mut Busy, (kind, t, len): (u8, f64, f64)) {
    match kind {
        0 => b.set_free_at(0, t),
        1 => b.book(0, t, t),
        _ => b.book(0, t, t + len),
    }
}

proptest! {
    #[test]
    fn first_fit_skips_the_prefix_the_old_scan_skipped(
        writes in prop::collection::vec((0u8..6, (0u32..400).prop_map(f64::from), 0.0f64..40.0), 1..40),
        queries in prop::collection::vec(((0u32..450).prop_map(f64::from), 0.0f64..60.0), 1..12),
    ) {
        let mut b = Busy::new(1);
        for w in writes {
            apply(&mut b, w);
            for &(earliest, dur) in &queries {
                let want = scan_from_zero(&b.booked[0], earliest, dur);
                prop_assert_eq!(b.first_fit(0, earliest, dur), want, "at {} for {}", earliest, dur);
            }
        }
    }
}

/// The boundary the binary search draws: a reservation ending EXACTLY at `earliest`
/// is over (the old `end <= t`), and one ending just after is not.
#[test]
fn a_reservation_ending_at_the_request_is_skipped_and_one_ending_after_is_not() {
    let mut b = Busy::new(1);
    b.book(0, 0.0, 10.0);
    b.book(0, 12.0, 20.0);
    assert_eq!(b.first_fit(0, 10.0, 2.0), 10.0, "the 2-minute hole at 10..12 fits");
    assert_eq!(b.first_fit(0, 10.0, 3.0), 20.0, "a 3-minute request waits past 12..20");
    assert_eq!(b.first_fit(0, 9.0, 1.0), 10.0, "inside 0..10 the request waits for its end");
}
