//! lrtf: Longest Remaining Time First, the preemptive form of LJF and the mirror of SRTF
//! (Silberschatz, Galvin and Gagne 10e, sec. 5.3.2 defines SRTF; LRTF is its standard
//! OS-course mirror, usually taught as a deliberately bad baseline, with no primary
//! paper). At every scheduling event the ready job with the LARGEST remaining processing
//! runs; remaining falls only by work actually received.
//!
//! Lab mapping (BRIEF): preemption only between steps. Remaining = declared minutes of the
//! steps not yet done; every margin below survives adding the 1-min measurement and 2-min
//! return (Q5). TIE RULE, stated: equal remaining goes FIFO by arrival at the instrument's
//! queue (Q2).
//!
//! Today (audit, group `preemptive`): the rank is a `service_time` label or the
//! step-count proxy, lowered by 15 per engine pass; "preemption" is booking order inside a
//! pass; and the node leg is argmax(busy).

use super::{assert_waiting, liquid_end, run, step, step_order};
use crate::harness::chain;

/// The largest remaining work goes first, and equal remaining goes FIFO.
///
/// Scenario: blocker E0 (300 min) holds `Inc` 4-304. Waiting from 9, 14 and 19: E1
/// (20 min), E2 (200 min), E3 (20 min).
///
/// By hand at 304 (E0's measurement has 1 min left, the least, so LRTF runs it last):
/// remaining E2 200 > E1 20 = E3 20. E2 runs 304-504; then E1 and E3 tie at 20 and E1
/// reached the queue first (9 < 19), so E1 504-524, E3 524-544. Step order after E0:
/// [2, 1, 3].
///
/// Today: FIFO, [1, 2, 3].
#[test]
fn the_largest_remaining_work_goes_first_and_ties_go_fifo() {
    let jobs = vec![
        chain(0.0, &[("Single/Long", 300.0)]),
        chain(5.0, &[("Single/Long", 20.0)]),
        chain(10.0, &[("Single/Long", 200.0)]),
        chain(15.0, &[("Single/Long", 20.0)]),
    ];
    let r = run("lrtf", jobs);
    let free = step(&r, "Inc", 0).end;
    assert_eq!(free, 304.0, "precondition: the blocker frees Inc at 304");
    assert_waiting(&r, "Inc", &[1, 2, 3], free);
    assert_eq!(step_order(&r, "Inc"), [0, 2, 1, 3], "LRTF: the 200-min job first, then the two 20-min jobs FIFO (the stated tie rule)");
}

/// Remaining, not total: a partly run job with a little left yields to a fresh job with
/// more left, even though its total is larger and it reached the queue first.
///
/// Scenario: blocker E0 (300 min) holds `Inc` 4-304. J = E1: a 100-min liquid step
/// (8-108) then a 10-min incubation, waiting at `Inc` from 108. K = E2: one 60-min
/// incubation submitted at 150, waiting from 154. Different instruments, so Q3 is moot.
///
/// By hand at 304: remaining(K) = 60 (63) > remaining(J) = 10 (13), so K runs 304-364 and
/// J after it. LJF on totals (J 110 > K 60) and FIFO at the queue (J since 108) would both
/// run J first.
///
/// Today: J 305-315, then K 315-375.
#[test]
fn the_largest_remaining_work_goes_first_not_the_largest_total() {
    let jobs = vec![chain(0.0, &[("Single/Long", 300.0)]), chain(1.0, &[("Multi/Short", 100.0), ("Single/Long", 10.0)]), chain(150.0, &[("Single/Long", 60.0)])];
    let r = run("lrtf", jobs);
    let free = step(&r, "Inc", 0).end;
    assert_eq!(free, 304.0, "precondition: the blocker frees Inc at 304");
    assert!(liquid_end(&r, 1) <= free, "precondition: J's 100-min liquid step is done before 304");
    assert_waiting(&r, "Inc", &[1, 2], free);
    let (j, k) = (step(&r, "Inc", 1).start, step(&r, "Inc", 2).start);
    assert!(k < j, "LRTF: K (60 min remaining) must take Inc before J (10 min remaining); got K at {k}, J at {j}");
}
