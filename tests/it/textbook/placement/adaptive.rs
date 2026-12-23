//! adaptive: a simlab heuristic, no published algorithm. Its own spec: adaptive.rs ("MCT-
//! inspired scoring using node busy time (when available), bench load (distribute across
//! benches), recent usage (avoid hot spots)"); priority.ts ("three normalized terms: when the
//! node is next free, how loaded its bench is, and how recently it was used ... a load
//! smoother"); descs.rs ("dynamic threshold adjustment", which names no mechanism at all and
//! is too vague to test); CHECKLIST.md ("routes experiments away from overloaded nodes").
//!
//! Reading taken (the most defensible one, in MINUTES): availability = minutes until the
//! candidate could start this step; bench load = outstanding minutes per instrument on the
//! bench; recent usage = booked minutes in a recent window. All three are relative to the
//! decision's clock, so the SAME relative state yields the SAME choice at any time of week,
//! and a load smoother never queues behind ~500 min of work beside an equivalent idle
//! instrument.
//!
//! Today (audit): every term multiplies the ABSOLUTE free-at timestamp by a factor built
//! from cumulative pick counts, so the choice flips with the time of week.

use super::{burst, split, twin};

/// Spec (load smoother, "routes away from overloaded nodes"), in minutes: invariant to
/// shifting every time by a constant.
///
/// Scenario (the audit's `p3` twin): two equivalent 10-min centrifuges; a long job
/// (submitted t=1) still has ~515 min to run on one of them when a 10-min probe arrives,
/// and the other has stood idle ~980 min. Late in the week (probe at 8990) and 7000 min
/// earlier (probe at 1990) the relative state is identical (preconditions). By hand, in
/// minutes: availability 0 on the idle centrifuge vs ~515 on the busy one; bench load per
/// instrument 0 vs ~257; recent usage lower on the idle one. Every term favours the idle
/// centrifuge, so the probe runs there with no wait, in both weeks. Today: late, it queues
/// 514 min behind the long job; early, it takes the idle one.
#[test]
fn adaptive_takes_the_idle_equivalent_at_any_time_of_week() {
    for shift in [7000.0, 0.0] {
        let t = twin("adaptive", 1, shift);
        let why = format!("adaptive spec: never queue behind {}'s ~515 min while {} is idle (shift {shift})", t.busy, t.idle);
        assert_eq!((t.chose.as_str(), t.wait), (t.idle.as_str(), 0.0), "{why}");
    }
}

/// Spec ("distribute across benches", "avoid hot spots"), in minutes: equal identical work
/// on equivalent instruments ends up as equal minutes per instrument; neither a bench's
/// instrument count nor its storage traffic makes it hot.
///
/// Scenario: 30 identical one-step plates (60 min on the instrument's own time) at t=0 on
/// three equivalent instruments, LA1 and LA2 on bench A (with the hotel), LB on bench B. By
/// hand: sending each plate where it starts earliest while keeping bench load per instrument
/// and recent booked minutes level keeps the three within one plate of each other and ends
/// 10 / 10 / 10, 600 min per instrument. Today: 9 / 9 / 12 — LB carries 720 min while bench A's carry 540 each.
#[test]
fn adaptive_spreads_identical_work_evenly_per_instrument() {
    let r = burst("adaptive");
    let s = split(&r);
    assert_eq!(s.iter().sum::<usize>(), 30, "precondition: every plate ran its step on one of the three");
    assert_eq!(s, [10, 10, 10], "adaptive spec: no hot spot; equal minutes per instrument (LA1, LA2, LB)");
}
