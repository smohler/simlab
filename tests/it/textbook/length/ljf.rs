//! ljf: Longest Job First, non-preemptive. When a server frees, start the arrived job with
//! the LARGEST processing time. On m identical machines its canonical form is Graham's LPT
//! list scheduling: jobs longest first, and each goes to the machine that becomes
//! available first; makespan <= (4/3 - 1/(3m)) OPT (Graham 1969, "Bounds on multiprocessing
//! timing anomalies", SIAM J. Appl. Math. 17(2); Pinedo, *Scheduling*, sec. 5.1).
//!
//! Lab mapping: job = experiment, length = its declared step minutes, machines = the
//! instruments of one class. All candidates are fresh one-step jobs, so Q5/Q6 do not
//! change any order here. Tie rule: FIFO at the instrument's queue (Q2).
//!
//! Today (audit, group `length`): the rank is `samples x (constants x steps + 45 x
//! step_weight label)`, which ignores declared durations; it orders admission only; and
//! the node leg is argmax(busy), the instrument that frees LATEST.

use super::{MEASURE, assert_serial, assert_waiting, busy_at, run, step, steps_at};
use crate::harness::chain;

/// LJF picks the longest waiting job at the free instant.
///
/// Scenario: a 300-min blocker E0 holds `Inc` 4-304; E1 (6 min) reaches `Inc` at 9 and E2
/// (200 min) at 14, both waiting.
///
/// By hand: at 304 LJF starts E2's 200-min step (at 304, or 305 if E0's 1-min measurement
/// goes first) and E1's 6-min step only after E2's ends at about 505.
///
/// Today: FIFO. E1 runs 305-311 and E2 312-512.
#[test]
fn the_longest_waiting_job_takes_the_freed_instrument() {
    let jobs = vec![chain(0.0, &[("Single/Long", 300.0)]), chain(5.0, &[("Single/Long", 6.0)]), chain(10.0, &[("Single/Long", 200.0)])];
    let r = run("ljf", jobs);
    let free = step(&r, "Inc", 0).end;
    assert_eq!(free, 304.0, "precondition: the blocker frees Inc at 304");
    assert_waiting(&r, "Inc", &[1, 2], free);
    let (short, long) = (step(&r, "Inc", 1).start, step(&r, "Inc", 2).start);
    assert!(long < short && long <= free + MEASURE, "LJF: at the free instant {free} the 200-min job must start before the 6-min one; got 200-min at {long}, 6-min at {short}");
}

/// LPT's machine choice: a job goes to the identical machine that is available first, so
/// no job waits at one centrifuge while its twin is idle.
///
/// Scenario (the audit's eq6 on the twin centrifuges): six one-step 60-min spin jobs at
/// t=0; retrieval makes them ready at 4, 8, 12, 16, 20, 24. Assumes `SpinA`/`SpinB` are
/// identical (same class, same 10-min time, zero transit) and serve one plate group at a
/// time (checked).
///
/// By hand (LPT, equal lengths so FIFO among them): E0 SpinA 4-64, E1 SpinB 8-68 (SpinB is
/// idle at 8), E2 SpinA 64-124, E3 SpinB 68-128, E4 SpinA 124-184, E5 SpinB 128-188. No job
/// waits while the other centrifuge is idle; makespan of the spin work 188.
///
/// Today: every job goes to SpinA (argmax busy): E1 waits 8-64 with SpinB idle, and the
/// spin work ends at 364.
#[test]
fn a_job_goes_to_the_centrifuge_available_first() {
    let r = run("ljf", (0..6).map(|_| chain(0.0, &[("Multi/Short", 60.0)])).collect());
    assert_serial(&r, "SpinA");
    assert_serial(&r, "SpinB");
    let visits: Vec<_> = [steps_at(&r, "SpinA"), steps_at(&r, "SpinB")].concat();
    assert_eq!(visits.len(), 6, "precondition: six 60-min spin steps");
    for v in &visits {
        let twin = if v.instrument.as_deref() == Some("SpinA") { "SpinB" } else { "SpinA" };
        let waited = v.start > v.arrive + 1e-9;
        assert!(!waited || busy_at(&r, twin, v.arrive), "LPT list scheduling: E{} waited at {:?} from {} while {twin} was idle", v.experiment_id, v.instrument, v.arrive);
    }
    let makespan = visits.iter().map(|v| v.end).fold(0.0, f64::max);
    assert_eq!(makespan, 188.0, "LPT on two identical centrifuges: the spin work ends at 188");
}
