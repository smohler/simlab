//! shortestqueue: Join-the-Shortest-Queue. Source: Winston, "Optimality of the shortest
//! line discipline", J. Appl. Prob. (1977); Harchol-Balter (2013), ch. 24. Each job joins
//! the server with the fewest jobs present (in service plus waiting). Instrument speed is
//! deliberately ignored.

use super::{gap_probe, lasting, three, two};
use crate::harness::{chain, file, run};

const RULE: &str = "shortestqueue";

/// **Property (JSQ, Winston 1977):** a burst of N equal jobs on k equal instruments, all
/// routed before any finishes, spreads N/k to each.
///
/// **Scenario:** [`three`] (Inc1, Inc2, Inc3 identical). Twelve experiments at 0, each one
/// incubate 60.
///
/// **By hand:** the one Store retrieves a plate every 3 min, so the plates reach the
/// incubators at 3, 6, ..., 36, before the first incubation can end at 63. No plate leaves
/// while the burst is routed. JSQ joins the instrument with the fewest plates, so the
/// counts go (1,0,0), (1,1,0), (1,1,1), (2,1,1), ... and end at (4,4,4) whatever the
/// tie-break. Each incubator does exactly four 60-min incubations.
///
/// **Today:** {Inc1: 10, Inc2: 1, Inc3: 1}. The queue length read is a 0/1 flag
/// ("anything booked past my ready time"). Once all three are booked it ties, and the
/// lowest id wins (audit: 26/2/2 on 30 jobs).
///
/// **Assumes:** Q1. Measurements (5 min) come after every incubation has been routed and
/// are not counted.
#[test]
fn shortestqueue_spreads_a_burst_evenly() {
    let r = run(RULE, &three(), &file((0..12).map(|_| chain(0.0, &[("Single/Long", 60.0)])).collect()));
    let all: Vec<_> = ["Inc1", "Inc2", "Inc3"].iter().flat_map(|n| lasting(&r, n, 60.0)).collect();
    assert_eq!(all.len(), 12, "precondition: twelve 60-min incubations");
    assert!(all.iter().all(|v| v.arrive < 63.0), "precondition: every plate arrives before any incubation can end");
    let counts: Vec<usize> = ["Inc1", "Inc2", "Inc3"].iter().map(|n| lasting(&r, n, 60.0).len()).collect();
    assert_eq!(counts, [4, 4, 4], "JSQ: twelve equal jobs on three equal incubators spread four each");
}

/// **Property (JSQ, Winston 1977):** a step joins the instrument with the fewest plates
/// present. A plate booked for later but still elsewhere is not in the queue.
///
/// **Scenario:** [`two`] with [`gap_probe`]: E0 at 0 incubates 450; E1 at 0 spends 395 on
/// the Centrifuge and then incubates 600; E2 at 20 incubates 50.
///
/// **By hand:** at 23, when E2 reaches the incubators, E0's incubator holds one plate (E0,
/// 3-453) and the other holds none (E1 is on the Centrifuge until about 400). 0 < 1, so E2
/// joins the other and starts at 23.
///
/// **Today:** E2 joins Inc1 and starts at 453. Inc2 counts as occupied because bookings
/// made ahead (E0's measurement, E1's incubation) end after E2's ready time, and the
/// tie goes to the lowest id.
///
/// **Assumes:** Q1. The assertion is on E2's incubation, not on measurements.
#[test]
fn shortestqueue_joins_the_incubator_with_no_plate_present() {
    let r = run(RULE, &two(), &gap_probe());
    let e0 = r.of(0)[1];
    let e2 = r.of(2)[1];
    assert_eq!((e0.start, e0.end, e2.arrive), (3.0, 453.0, 23.0), "precondition: E0 incubates 3-453, E2 reaches the incubators at 23");
    let other = if e0.instrument.as_deref() == Some("Inc1") { "Inc2" } else { "Inc1" };
    assert!(!r.rows.iter().any(|w| w.experiment_id != 2 && w.instrument.as_deref() == Some(other) && w.arrive <= 23.0 && 23.0 < w.end), "precondition: at 23 no plate is at {other}");
    assert_eq!((e2.instrument.as_deref(), e2.start), (Some(other), 23.0), "JSQ: E2 joins {other} (0 plates) at once, not E0's incubator (1 plate)");
}
