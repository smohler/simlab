//! benchaware: a simlab heuristic, no published algorithm. Its own spec: benchaware.rs
//! ("actively balances load across physical benches. Tracks per-bench utilization and
//! strongly penalizes overloaded benches"); advanced.ts ("penalizes overloaded benches hard,
//! so work spreads geographically"). descs.rs adds "locality", which no source defines; it
//! is not tested here. The nearest literature is join-the-least-loaded server group, with
//! load measured as outstanding work.
//!
//! Reading taken, in MINUTES: a bench's load is its outstanding minutes of work PER
//! INSTRUMENT (so a bench is not "overloaded" for having more instruments); a step goes to
//! the least-loaded bench, then to the instrument where it starts earliest. Both readings
//! are relative to the decision's clock, so the choice does not depend on time of week.
//!
//! Today (audit): "utilization" is a count of scheduler picks per bench (mostly storage
//! picks), multiplied by absolute free-at timestamps.

use super::{burst, split, twin};

/// Spec: penalize the overloaded bench — the one with more outstanding minutes per
/// instrument — at any time of week.
///
/// Scenario (the audit's `p3b` twin): two equivalent 10-min centrifuges on benches A and
/// B, two instruments per bench. A long job (submitted t=0) still has ~515 min to run on one
/// centrifuge when a 10-min probe arrives; the other centrifuge has been idle ~980 min (both
/// preconditions, read off the timetable, so they hold wherever the long job landed). By
/// hand: the busy centrifuge's bench carries ~515 / 2 = 257 outstanding min per instrument, the
/// other bench 0, so the probe goes to the idle centrifuge with no wait, in both weeks.
/// Today: late in the week it waits 510 min on the bench running the 9500-min job; early it
/// takes the idle one.
#[test]
fn benchaware_avoids_the_bench_with_outstanding_work_at_any_time_of_week() {
    for shift in [7000.0, 0.0] {
        let t = twin("benchaware", 0, shift);
        let why = format!("benchaware spec: {}'s bench is overloaded, {} is idle (shift {shift})", t.busy, t.idle);
        assert_eq!((t.chose.as_str(), t.wait), (t.idle.as_str(), 0.0), "{why}");
    }
}

/// Spec: spread work so that no bench is more loaded per instrument than another; a bench
/// with two instruments is not hotter than a bench with one for that reason.
///
/// Scenario: 30 identical one-step plates (60 min on the instrument's own time) at t=0;
/// three equivalent instruments, LA1 and LA2 on bench A (with the hotel), LB on bench B.
/// By hand, sending each plate to the bench with the least outstanding minutes per
/// instrument, then to its earliest-free instrument: A, B, A, A, B, A, ... so bench A takes
/// 20 plates over two instruments and bench B 10 over one: 10 / 10 / 10, i.e. 600 min of
/// work per instrument everywhere. Today: 9 / 8 / 13 — bench B's lone instrument carries
/// 780 min while bench A's carry 540 and 480.
#[test]
fn benchaware_balances_minutes_per_instrument_across_benches() {
    let r = burst("benchaware");
    let s = split(&r);
    assert_eq!(s.iter().sum::<usize>(), 30, "precondition: every plate ran its step on one of the three");
    assert_eq!(s, [10, 10, 10], "benchaware spec: equal outstanding minutes per instrument on every bench (LA1, LA2, LB)");
}
