//! mlfq: Multi-Level Feedback Queue (Corbato et al. 1962, CTSS), rules as in Arpaci-Dusseau,
//! OSTEP ch. 8: (1) a higher queue runs before a lower one; (2) equal levels run round robin;
//! (3) a new job enters the TOP queue; (4) once a job has used its time allotment at a level
//! it is demoted one level; (5) every S time units all jobs are boosted to the top. It learns
//! from consumed service, so short jobs finish in the top queues without declaring a length.
//!
//! Lab form: job = experiment, processor = `Inc`, the allotment is minutes of instrument time,
//! charged when a step ends and acted on at the next step boundary (a running step is never
//! interrupted).

use super::{INC, LAB, incubations};
use crate::harness::{chain, file, run_with};

/// Demotion by consumed service. Scenario: experiments 0 and 1 (t=0) each run four 60-min
/// incubations; experiment 2 (submitted t=100) runs one 10-min incubation. All at default
/// priority, storage out of the way.
///
/// By hand (assumes a top-level allotment of at most one 60-min step, e.g. the audit's
/// 30/60/120; boost period longer than this 3-hour scenario): 0 runs ~3.5-63.5 and is demoted;
/// 1, waiting since ~6.5, runs ~63.5-123.5 and is demoted when it ends. Experiment 2 has been
/// waiting at `Inc` since ~t=103 at the TOP level, while 0's second step (level 1) has waited
/// since ~63.5. At ~123.5 MLFQ serves 2 first: rule 1 over FIFO. So 2's incubation starts
/// before 0's second step does.
///
/// Today: mlfq never demotes (its feedback lives in a hook the engine never calls); 2 waits
/// behind the long jobs' later steps.
#[test]
fn a_job_that_used_its_allotment_yields_to_a_new_job() {
    let long = || chain(0.0, &[("Single/Long", 60.0); 4]);
    let exps = vec![long(), long(), chain(100.0, &[("Single/Long", 0.0)])];
    let r = run_with("mlfq", LAB, &file(exps), 42, |p, _| p.storage_capacity = 1000);
    let (zero, short) = (r.at(INC).into_iter().filter(|v| v.experiment_id == 0).collect::<Vec<_>>(), r.start(2, INC));
    assert_short_had_to_queue(&r, zero[1].arrive);
    assert!(
        short < zero[1].start,
        "MLFQ rule 4 + rule 1: a job demoted for using its allotment runs after a new top-level job; \
         2 started at {short} but 0's second step started at {}",
        zero[1].start
    );
}

/// Preconditions: 0's second step was already waiting when 2 reached `Inc`, and `Inc` was busy
/// then, so 2 had to queue behind it.
fn assert_short_had_to_queue(r: &crate::harness::Run, zero_second_ready: f64) {
    let arrive = r.at(INC).into_iter().find(|v| v.experiment_id == 2).expect("2 visits Inc").arrive;
    assert!(zero_second_ready < arrive, "precondition: 0's second step was waiting before 2 arrived");
    assert!(r.at(INC).into_iter().any(|v| v.start <= arrive && arrive < v.end), "precondition: Inc was busy when 2 arrived");
}

/// Priority direction. Scenario: six identical experiments (three 10-min incubations each) at
/// t=0; 0..2 have priority 9, 3..5 priority 1. "Higher means more urgent" (the priority
/// parameter's documentation).
///
/// By hand: under textbook rule 3 every new job enters the top queue, so all six are level 0
/// and served round robin in arrival order, 0..2 first; under the stated adaptation that seeds
/// the starting level from priority, higher priority starts in a HIGHER queue, so 0..2 go
/// first as well. Either way none of 3..5 starts on `Inc` before all of 0..2 have started.
///
/// Today: mlfq seeds its level from the priority NUMBER with lowest first, so the
/// priority-1 experiments are admitted and served first, the reverse of "higher is more urgent".
#[test]
fn a_higher_priority_never_starts_in_a_lower_queue() {
    let exps = (0..6).map(|i| with_priority(incubations(0.0, 3), if i < 3 { 9 } else { 1 })).collect();
    let r = run_with("mlfq", LAB, &file(exps), 42, |p, _| p.storage_capacity = 1000);
    let first = |i: usize| r.start(i, INC);
    let urgent_last = (0..3).map(first).fold(f64::NEG_INFINITY, f64::max);
    let lax_first = (3..6).map(first).fold(f64::INFINITY, f64::min);
    assert!(r.at(INC).iter().filter(|v| v.start > v.arrive).count() >= 3, "precondition: a queue forms at Inc");
    assert!(
        urgent_last < lax_first,
        "MLFQ: higher priority never starts in a lower queue; last priority-9 first start {urgent_last}, \
         first priority-1 start {lax_first}"
    );
}

/// `exp` with its file-level `priority` set.
fn with_priority(mut exp: serde_json::Value, priority: u8) -> serde_json::Value {
    exp["priority"] = priority.into();
    exp
}
