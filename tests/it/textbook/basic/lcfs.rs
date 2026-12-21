//! lcfs: Last-Come-First-Served, non-preemptive (a stack). Source: Kleinrock, Queueing
//! Systems Vol. 1 (1975); Harchol-Balter, Performance Modeling and Design of Computer
//! Systems (2013), ch. 30. When the server frees, the most recent arrival goes first.

use super::{idle_bypasses, lasting, one, order_lasting, two};
use crate::harness::{chain, file, run};

const RULE: &str = "lcfs";

/// **Property (Kleinrock 1975, LCFS):** when an instrument frees, the plate that reached
/// its queue most recently is served first. The Store is an instrument too.
///
/// **Scenario:** [`one`]. E0..E3 submitted at 0, 1, 2, 3, each one incubate 100.
///
/// **By hand:** the Store retrieves one plate at a time (3 min each) and is itself a stack. E0
/// is retrieved first (nothing else is waiting) and reaches Inc at 3, where it runs 3-103. When
/// the Store frees at 3, the newer submissions waiting to be fetched go newest first, so the
/// plates reach Inc in an order that is NOT submission order. The same-instant order at t=3
/// (E3's submission against E0's retrieval completing) is an engine convention, so no exact
/// order is asserted. What LCFS fixes is the decision at every Inc start after E0's: of the
/// 100-min plates waiting at that moment (arrived, not started), the served one is the one that
/// arrived at Inc most recently.
///
/// **Today:** the Store and Inc serve first-come, so the plate served is the oldest waiting.
///
/// **Assumes:** step-level LCFS at every instrument (Q1: every instrument's queue is ordered by
/// the rule's discipline). Q3 only for the measurement leg, which is excluded.
#[test]
fn lcfs_serves_the_newest_waiting_plate_first() {
    let experiments = (0..4).map(|i| chain(f64::from(i), &[("Single/Long", 100.0)])).collect();
    let r = run(RULE, &one(), &file(experiments));
    assert_eq!(order_lasting(&r, "Inc", 100.0)[0], 0, "precondition: E0 takes the empty incubator first");
    let mut plates = lasting(&r, "Inc", 100.0);
    plates.sort_by(|a, b| a.start.total_cmp(&b.start));
    let first = plates[0];
    assert_eq!((first.experiment_id, first.end), (0, 103.0), "precondition: E0 incubates first, until 103");
    let waiting = plates.iter().filter(|v| v.experiment_id != 0 && v.arrive < 103.0).count();
    assert_eq!(waiting, 3, "precondition: E1-E3 all wait at Inc when it frees at 103");
    for served in &plates[1..] {
        let newest = plates.iter().filter(|w| w.arrive <= served.start && w.start >= served.start).map(|w| w.arrive).fold(f64::MIN, f64::max);
        assert!(served.arrive >= newest, "LCFS: E{} started at {} but a plate that arrived at {newest} was waiting", served.experiment_id, served.start);
    }
}

/// **Property (work conservation):** every textbook LCFS on c servers (M/M/c LCFS) is
/// non-idling: no job waits while a server is idle. LCFS says nothing about which server a
/// job joins, so lcfs routes neutrally (audit rule_fix). A neutral router never parks a
/// plate at a busy incubator while an identical one holds no plate.
///
/// **Scenario:** [`two`] (Inc1, Inc2 identical). Six experiments at 0, each one incubate 60.
///
/// **By hand:** the plates reach the incubators at 3, 6, 9, 12, 15, 18 (whichever order the
/// Store serves them). The first takes one incubator (3-63). The second, at 6, finds the
/// other incubator empty and takes it (6-66). The other four arrive while both are busy
/// and wait; none can bypass an idle incubator. Expected bypasses: none.
///
/// **Today:** every incubation goes to Inc1, the instrument with the most work booked
/// (`pick_lcfs` = argmax busy). The second plate waits at Inc1 from 6 to 63 while Inc2
/// holds nothing, and Inc2 only does measurements.
///
/// **Assumes:** Q1 (routing at ready time into per-instrument queues). Measurements
/// (5 min) are excluded from the check, so today's random measurement pick (P9) cannot
/// cause a bypass on its own.
#[test]
fn lcfs_never_parks_a_plate_at_a_busy_incubator_while_another_is_empty() {
    let r = run(RULE, &two(), &file((0..6).map(|_| chain(0.0, &[("Single/Long", 60.0)])).collect()));
    let incubations: Vec<_> = r.rows.iter().filter(|v| (v.end - v.start - 60.0).abs() < 1e-9).collect();
    assert_eq!(incubations.len(), 6, "precondition: six 60-min incubations");
    assert!(incubations.iter().all(|v| v.arrive < 63.0), "precondition: all six arrive before any incubation can end");
    assert!(incubations.iter().any(|v| v.start > v.arrive), "precondition: the burst contends (some plate waits)");
    let bypasses = idle_bypasses(&r, &["Inc1", "Inc2"], 60.0);
    assert!(bypasses.is_empty(), "work conservation: no plate waits at a busy incubator while the other holds none: {bypasses:?}");
}
