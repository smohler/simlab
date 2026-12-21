//! srtf: Shortest Remaining Time First (SRPT), the preemptive form of SJF. At every
//! scheduling event the job with the least REMAINING processing runs; remaining falls only
//! by work actually received. Minimises mean response time on one server (Schrage 1968,
//! "A proof of the optimality of the shortest remaining processing time discipline",
//! Operations Research 16(3); Silberschatz, Galvin and Gagne 10e, sec. 5.3.2).
//!
//! Lab mapping (BRIEF): preemption only between steps, a running step is never
//! interrupted. Remaining = the declared minutes of the steps not yet done; the margins
//! below survive adding the 1-min measurement and 2-min return (Q5).
//!
//! Today (sample journal, srtf): the rank is a `service_time` label or the step-count
//! proxy, lowered by a constant 15 per engine pass; "preemption" only reorders bookings
//! within a pass, and walks book ahead, so the cut-in point follows the pass count, not
//! simulated time: the short job finished at 447 (here 417) for every arrival from 10 to 300.

use super::{assert_waiting, liquid_end, run, step, steps_at};
use crate::harness::{Run, chain};

/// L = E0: six 100-min steps from t=0. S = E1: one 10-min step submitted at `at`.
fn long_then_short(at: f64) -> Run {
    run("srtf", vec![chain(0.0, &[("Single/Long", 100.0); 6]), chain(at, &[("Single/Long", 10.0)])])
}

/// When `Inc` must start S: at the end of the L step running when S reached `Inc`, or at
/// once if `Inc` was idle then (e.g. L in a Q3 detour through storage).
fn boundary_after(r: &Run) -> f64 {
    let s = step(r, "Inc", 1);
    let running = steps_at(r, "Inc").into_iter().find(|v| v.experiment_id == 0 && v.start <= s.arrive && s.arrive < v.end);
    running.map_or(s.arrive, |v| v.end)
}

/// A short job that arrives while a long multi-step job is mid-step takes the instrument
/// at the long job's next step boundary, and so its finish moves with its arrival.
///
/// By hand (no Q3 detour; the test reads boundaries off the timetable so a detour does
/// not change it): L runs 4-104, 104-204, 204-304, ... S retrieves in 4 min.
/// - S at 10 reaches `Inc` at 14, during L's step 1. At 104 S's remaining (10) is far
///   below L's (500), so S runs 104-114, measures 114-115 (remaining 1 < 500) and returns
///   115-117. S finishes at 117.
/// - S at 150 (reaches 154, in step 2): S runs 204-214, finishes 217.
/// - S at 250 (reaches 254, in step 3): S runs 304-314, finishes 317.
///
/// Today: S's step starts at 204 for arrivals 10 and 150, and S finishes at 417 for all three.
#[test]
fn a_short_arrival_takes_the_instrument_at_the_next_step_boundary() {
    let mut finishes = Vec::new();
    for at in [10.0, 150.0, 250.0] {
        let r = long_then_short(at);
        let s = step(&r, "Inc", 1);
        assert!(s.arrive < r.finish(0), "precondition: S (submitted {at}) reached Inc at {} while L was still in the lab", s.arrive);
        let due = boundary_after(&r);
        assert_eq!(s.start, due, "SRTF at step boundaries: S (submitted {at}, at Inc {}) must start at L's next boundary {due}", s.arrive);
        finishes.push(r.finish(1));
    }
    assert!(finishes.windows(2).all(|w| w[0] < w[1]), "SRTF decides in simulated time: S's finish must move with its arrival, got {finishes:?}");
}

/// The least REMAINING work goes next, not the least total work: a partly run job with a
/// little left beats a fresh job whose total is smaller than the first job's total.
///
/// Scenario: blocker E0 (300 min) holds `Inc` 4-304. M = E1: one 60-min incubation,
/// submitted 1, waiting at `Inc` from 8. L = E2: a 200-min liquid step (LiqA 12-212), then
/// a 10-min incubation, waiting at `Inc` from 212. Different instruments, so Q3 is moot.
///
/// By hand at 304: remaining(L) = 10 (13 with measure and return), remaining(M) = 60 (63),
/// while total(L) = 210 > total(M) = 60. SRTF runs L's step first (after E0's 1-min
/// measurement, remaining 1): L 305-315, then M. SJF on totals, and FIFO at the queue
/// (M has waited since 8), would both run M first.
///
/// Today: M 305-365, then L 366-376.
#[test]
fn the_least_remaining_work_goes_next_not_the_least_total() {
    let jobs = vec![chain(0.0, &[("Single/Long", 300.0)]), chain(1.0, &[("Single/Long", 60.0)]), chain(2.0, &[("Multi/Short", 200.0), ("Single/Long", 10.0)])];
    let r = run("srtf", jobs);
    let free = step(&r, "Inc", 0).end;
    assert_eq!(free, 304.0, "precondition: the blocker frees Inc at 304");
    assert!(liquid_end(&r, 2) <= free, "precondition: L's 200-min liquid step is done before 304");
    assert_waiting(&r, "Inc", &[1, 2], free);
    let (m, l) = (step(&r, "Inc", 1).start, step(&r, "Inc", 2).start);
    assert!(l < m, "SRTF: L (10 min remaining) must take Inc before M (60 min remaining); got L at {l}, M at {m}");
}
