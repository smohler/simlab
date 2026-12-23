//! fcfs: First-Come-First-Served at each instrument. Source: Kleinrock, Queueing Systems
//! Vol. 1 (1975), sec. 1.6; in a network of stations FCFS is applied at each station, by
//! arrival at that station's queue (Q2).

use super::{one, order_lasting, overtakes};
use crate::harness::{chain, file, run};

const RULE: &str = "fcfs";

/// **Property (Kleinrock 1975, FIFO at a station):** at an instrument, a plate that has
/// waited longer is always served first. If `a` reached Inc before `b`, `b` never starts first.
///
/// **Scenario:** [`one`] (one Store, one Centrifuge, one Inc). E0 at 0: incubate 100, spin 10,
/// incubate 100. E1 at 1 and E2 at 2: incubate 100.
///
/// **By hand:** retrievals take 3 min each, one at a time, so the plates reach Inc at
/// E0 3, E1 6, E2 9. E0 runs 3-103, goes to the Centrifuge (103-113) and is back at Inc at 113.
/// At 103 E1 (since 6) and E2 (since 9) wait: E1 103-203. At 203 E2 (since 9), E0 (since 113)
/// and E1's measurement (since >= 203) wait: E2 203-303, E0 303-403, then the measurements.
/// The 100-min visits start in the order [0, 1, 2, 0], with zero overtakes.
///
/// **Today:** E0's second step, which reached Inc at 113, starts at 113, ahead of E1, which
/// has waited since 6: order [0, 0, 1, 2]. The order is the engine's booking pass.
///
/// **Assumes:** Q2. Q3 only for the measurement leg, and its duration changes nothing here.
#[test]
fn fcfs_serves_the_plate_that_waited_longest() {
    let experiments = vec![
        chain(0.0, &[("Single/Long", 100.0), ("Multi/Short", 10.0), ("Single/Long", 100.0)]),
        chain(1.0, &[("Single/Long", 100.0)]),
        chain(2.0, &[("Single/Long", 100.0)]),
    ];
    let r = run(RULE, &one(), &file(experiments));
    let first = r.at("Inc")[0];
    assert_eq!((first.experiment_id, first.start, first.end), (0, 3.0, 103.0), "precondition: E0 incubates first, 3-103");
    for e in [1, 2] {
        assert!(r.at("Inc").iter().any(|v| v.experiment_id == e && v.arrive < 103.0), "precondition: E{e} waits at Inc before 103");
    }
    let order = order_lasting(&r, "Inc", 100.0);
    assert_eq!(order, [0, 1, 2, 0], "FCFS: the plate that waited longest at Inc goes next (overtakes: {:?})", overtakes(&r, "Inc"));
    assert!(overtakes(&r, "Inc").is_empty(), "FCFS: no plate is overtaken at Inc");
}

/// **Property (Kleinrock 1975, FIFO at a station):** a plate that reaches a busy instrument
/// starts as soon as the visit in progress ends, because every later request arrives after
/// it. So its start moves with its submit time.
///
/// **Scenario:** [`one`]. L = E0 at 0: six consecutive incubate 100 steps. S = E1 at `t`:
/// one incubate 10, for t = 10 and t = 150.
///
/// **By hand:** L runs its first step 3-103. Under Q3, L leaves Inc between two consecutive
/// steps (through storage), so its next request reaches Inc only after the step ends.
/// - t = 10: S reaches Inc at 13 during L's step 1 (3-103), so S starts at 103.
/// - t = 150: S reaches Inc at 153 during L's step 2 (103 + the storage pass, to 203 + that
///   pass), so S starts when that step ends.
///
/// In both runs, S starts when the L visit in progress at its arrival ends.
///
/// **Today:** S starts at 303 for both t: L books three steps back to back, so the outcome
/// is set by pass count, not by simulated time (audit probe c).
///
/// **Assumes:** Q2, Q3 (no step here is time-sensitive).
#[test]
fn fcfs_a_late_plate_goes_before_the_long_jobs_next_step() {
    for t in [10.0, 150.0] {
        let experiments = vec![chain(0.0, &[("Single/Long", 100.0); 6]), chain(t, &[("Single/Long", 10.0)])];
        let r = run(RULE, &one(), &file(experiments));
        let s = r.at("Inc").into_iter().find(|v| v.experiment_id == 1).expect("S visits Inc");
        let held = r.at("Inc").into_iter().find(|v| v.experiment_id == 0 && v.start <= s.arrive && s.arrive < v.end);
        let held = held.unwrap_or_else(|| panic!("precondition (t={t}): S reaches Inc while one of L's steps runs"));
        assert_eq!(s.arrive, t + 3.0, "precondition (t={t}): S reaches Inc 3 min after submission");
        assert_eq!(s.start, held.end, "FCFS (t={t}): S, waiting since {}, starts when L's step in progress ends", s.arrive);
    }
}
