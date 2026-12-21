//! sjf: Shortest Job First (Shortest Process Next), NON-preemptive. Whenever the server
//! frees, start the job that has already arrived and has the least processing time; a
//! running job is never interrupted, and only jobs present at the free instant compete.
//! With all jobs present on one server it minimises mean flow time (Smith 1956, the SPT
//! rule; Conway, Maxwell and Miller, *Theory of Scheduling*, 1967; Silberschatz, Galvin
//! and Gagne, *Operating System Concepts* 10e, sec. 5.3.2).
//!
//! Lab mapping: job = experiment, processing time = its declared step minutes, server =
//! the one incubator `Inc`. Every candidate here is a fresh one-step job, so Q6 (total
//! work, imminent step, or remaining work) gives the same order.
//!
//! Today (audit, group `length`): sjf orders only ADMISSION, on a random `service_time`
//! label or, in experiment files, on the `62 + 30 x steps` proxy that ignores declared
//! durations. Once admitted, walks book ahead in admission order, so at the instrument it
//! is first-come.

use super::{MEASURE, assert_waiting, run, run_cap, step, step_order};
use crate::harness::chain;

/// A 300-min blocker E0 holds `Inc` 4-304. Waiting when it frees: E1 (300 min, reached
/// `Inc` at 9) and E2 (6 min, reached it at 14).
fn blocker_long_short() -> Vec<serde_json::Value> {
    vec![chain(0.0, &[("Single/Long", 300.0)]), chain(5.0, &[("Single/Long", 300.0)]), chain(10.0, &[("Single/Long", 6.0)])]
}

/// SJF picks the shortest waiting job at the free instant, whoever arrived first.
///
/// By hand: E0 retrieves 0-4 and runs 4-304. E1 retrieves 5-9, E2 10-14; both wait. At 304
/// SJF starts E2's 6-min step (at 304, or at 305 if E0's own 1-min measurement goes first
/// under a remaining-work granularity) and E1's 300-min step only after it. E2 finishes by
/// 305 + 6 + 1 + 2 = 314.
///
/// Today: E1 runs 305-605 and E2 waits until 606 (finish 615), the FIFO order.
#[test]
fn the_shortest_waiting_job_takes_the_freed_instrument() {
    let r = run("sjf", blocker_long_short());
    let free = step(&r, "Inc", 0).end;
    assert_eq!(free, 304.0, "precondition: the blocker frees Inc at 304");
    assert_waiting(&r, "Inc", &[1, 2], free);
    let (long, short) = (step(&r, "Inc", 1).start, step(&r, "Inc", 2).start);
    assert!(short < long && short <= free + MEASURE, "SJF: at the free instant {free} the 6-min job must start before the 300-min one; got 6-min at {short}, 300-min at {long}");
}

/// SPT order on a deep queue, and SPT's reason to exist: lower mean flow than FIFO.
///
/// Scenario (the audit's b1): six one-step jobs submitted at t=0 with 300, 10, 200, 20,
/// 100, 50 min. All six wait at the Store at t=0, and under Q1 sjf's discipline also picks
/// at the Store, so the Store retrieves by least total work.
///
/// By hand: the retrieval order at `Hotel` (each experiment's first visit) is the SPT order
/// [1, 3, 5, 4, 2, 0], and the incubator then runs them in that order (SPT over all six,
/// non-preemptive). Mean flow of E1-E5 is far below FIFO's bound: FIFO (id order) cannot do
/// better than its step ends 314, 514, 534, 634, 684: mean >= 536. Q3 parks can delay a
/// measurement behind the next step.
///
/// Today (before the rebuild): id order [0, 1, 2, 3, 4, 5]; finishes 518, 539, 640, 691, 693.
#[test]
fn a_deep_queue_runs_shortest_first_and_beats_fifo_mean_flow() {
    let jobs = [300.0, 10.0, 200.0, 20.0, 100.0, 50.0].iter().map(|&d| chain(0.0, &[("Single/Long", d)])).collect();
    let r = run("sjf", jobs);
    let mut retrieved: Vec<usize> = Vec::new();
    for v in super::visits(&r, "Hotel") {
        if !retrieved.contains(&v.experiment_id) {
            retrieved.push(v.experiment_id);
        }
    }
    assert_eq!(retrieved, [1, 3, 5, 4, 2, 0], "precondition: under Q1 sjf also orders the Store's retrievals by least total work");
    assert_eq!(step_order(&r, "Inc"), [1, 3, 5, 4, 2, 0], "SJF: waiting jobs run in shortest-processing-time order");
    let mean = (1..6).map(|e| r.finish(e)).sum::<f64>() / 5.0;
    assert!(mean < 536.0, "SPT minimises mean flow: mean finish {mean} must beat FIFO's lower bound 536");
}

/// SJF is non-anticipating and work-conserving: only jobs present at the free instant
/// compete, and a waiting job never idles at a free instrument for one not yet arrived.
///
/// Scenario (the audit's wc, storage_capacity = 1): E0 300 min at t=0; E1 three 40-min
/// steps at t=5; E2 one 10-min step at t=400. E0 holds the only slot until its return
/// ends at 307, so E1 is the only arrived candidate and enters at 307.
///
/// By hand: E1 retrieves 307-311 and runs its steps back to back (311-351, 351-391,
/// 391-431, plus any Q3 detour through storage). E2 cannot even enter before E1 leaves,
/// and in any case had not arrived when E1's third step became ready, so that step starts
/// the moment it arrives at `Inc`.
///
/// Today: the admission clock ran ahead, E2 was let in at 400 beside E1 (overrunning the
/// one slot) and took `Inc` at 404, while E1's third step, ready at 391, waited until 415.
#[test]
fn a_job_that_has_not_arrived_cannot_take_the_instrument() {
    let jobs = vec![chain(0.0, &[("Single/Long", 300.0)]), chain(5.0, &[("Single/Long", 40.0); 3]), chain(400.0, &[("Single/Long", 10.0)])];
    let r = run_cap("sjf", jobs, 1);
    let entered = r.of(1)[0].start;
    assert!(entered < 400.0, "precondition: E1 entered at {entered}, before E2 was submitted at 400");
    let last = *super::steps_at(&r, "Inc").iter().rfind(|v| v.experiment_id == 1).expect("E1 has steps");
    assert!(last.start <= last.arrive + 1e-9, "SJF is work-conserving and non-anticipating: E1's step ready at {} waited until {} for a job submitted at 400", last.arrive, last.start);
}
