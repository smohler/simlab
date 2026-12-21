//! priority: non-preemptive priority scheduling. Source: Silberschatz, Galvin and Gagne,
//! Operating System Concepts 10e, sec. 5.3.4; Liu, Real-Time Systems, ch. 4-6. When the
//! resource frees, the highest-priority ready job takes it; equal priorities go FCFS.
//! Applied at each instrument (Q1): a plate carries its experiment's priority on every
//! visit, measurement included. Priorities are declared in the file (an external label,
//! a real input).

use super::{inversions, lasting, one, order_lasting, with_priority};
use crate::harness::{chain, file, run};

const RULE: &str = "priority";

/// **Property (Silberschatz 5.3.4):** when an instrument frees, the highest-priority plate
/// waiting there goes next, on every visit, not only on the first.
///
/// **Scenario:** [`one`]. E0..E5 at 0 with priorities [1, 5, 3, 9, 2, 7], each one
/// incubate 60, then a 5-min measurement on the same Inc (audit `A.json`).
///
/// **By hand:** E3 (p9) is retrieved first and runs 3-63. Every other incubation is at Inc
/// by 18. Each time Inc frees it takes the highest priority present. A measurement carries
/// its experiment's priority, so E3's (p9) and E5's (p7) measurements go ahead of E1's (p5)
/// incubation as soon as they are waiting. The 60-min order is [3, 5, 1, 2, 4, 0], the
/// finish order is E3, E5, E1, E2, E4, E0, and the expected number of inversions is 0.
///
/// **Today:** the first visits are in priority order (admission does that), but the
/// measurements interleave behind lower priorities. E1 (p5) starts at 128 while E5's
/// measurement (p7) has waited since 123, and there are 4 inversions in all.
///
/// **Assumes:** Q1, Q2 (FCFS among equals). Q3 only for the measurement leg: a waiting
/// measurement counts from its observed arrival, so the storage pass's length does not
/// matter.
#[test]
fn priority_the_highest_waiting_priority_goes_next() {
    let priority = [1u8, 5, 3, 9, 2, 7];
    let experiments = priority.iter().map(|&p| with_priority(p, chain(0.0, &[("Single/Long", 60.0)]))).collect();
    let r = run(RULE, &one(), &file(experiments));
    let first = lasting(&r, "Inc", 60.0)[0];
    assert_eq!((first.experiment_id, first.end), (3, 63.0), "precondition: E3 (p9) incubates first, until 63");
    assert!(lasting(&r, "Inc", 60.0).iter().all(|v| v.arrive < 63.0), "precondition: all six incubations wait at Inc by 63");
    assert_eq!(order_lasting(&r, "Inc", 60.0), [3, 5, 1, 2, 4, 0], "precondition: incubations in priority order");
    let found = inversions(&r, "Inc", &priority);
    assert!(found.is_empty(), "priority: no plate starts while a higher-priority plate waits; (started, waiting): {found:?}");
}

/// **Property (Silberschatz 5.3.4):** a high-priority plate that arrives late goes next
/// once the step in progress ends (non-preemptive), ahead of every lower-priority plate
/// that arrived before it.
///
/// **Scenario:** [`one`]. E0..E4 at 0, priority 1, each one incubate 60. H = E5 at 30,
/// priority 9, one incubate 60 (audit `C<t>`).
///
/// **By hand:** the Store retrieves E0-E4 by 15 and H at 30-33. E0 runs 3-63. At 63, E1-E4
/// (p1) and H (p9, since 33) wait, so H runs 63-123.
///
/// **Today:** H starts at 328, after all five p1 incubations and four measurements.
/// Priority only reorders the admission queue, and H was submitted after the others had
/// been admitted (audit: a 1-minute delay moves H from first to last).
///
/// **Assumes:** Q1, non-preemptive within a step.
#[test]
fn priority_a_late_urgent_plate_goes_next() {
    let mut experiments: Vec<_> = (0..5).map(|_| with_priority(1, chain(0.0, &[("Single/Long", 60.0)]))).collect();
    experiments.push(with_priority(9, chain(30.0, &[("Single/Long", 60.0)])));
    let r = run(RULE, &one(), &file(experiments));
    let first = lasting(&r, "Inc", 60.0)[0];
    assert_eq!((first.experiment_id, first.start, first.end), (0, 3.0, 63.0), "precondition: E0 incubates 3-63");
    let h = lasting(&r, "Inc", 60.0).into_iter().find(|v| v.experiment_id == 5).expect("H incubates");
    assert_eq!(h.arrive, 33.0, "precondition: H reaches Inc at 33, while E0 runs");
    assert_eq!(h.start, 63.0, "priority: H (p9), waiting since 33, takes Inc when E0's step ends");
}
