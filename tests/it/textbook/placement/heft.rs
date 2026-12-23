//! heft, Heterogeneous Earliest Finish Time: Topcuoglu, Hariri & Wu, "Performance-Effective
//! and Low-Complexity Task Scheduling for Heterogeneous Computing", IEEE TPDS 13(3), 2002.
//! Phase 1: rank_u(i) = mean_w(i) + max over successors j of (mean_c(i, j) + rank_u(j)),
//! with mean_w the task's mean execution time over the processors able to run it; tasks are
//! served in DESCENDING rank_u. Phase 2: each goes to the processor of minimum EFT.
//! critical (Hu 1961; Kasahara & Narita 1984 CP/MISF) is merged into heft (Q9): its intent,
//! the longest remaining path is served first whenever a processor frees, is rank_u's.
//!
//! Lab mapping: a task is a step; mean_w is the declared duration, else the mean
//! `processing_time` of the instruments of the step's class; mean_c is transit. Across
//! experiments, the waiting step with the larger rank_u gets a freed instrument first.
//! The contended instrument is a Multi/Short centrifuge that serves one plate at a time today
//! (asserted); this assumes Q7 keeps it so. Ranks below are far apart, so Q5 (whether
//! transit, storage and measurement count as work) cannot change any expected order.
//!
//! Today (audit): the rank is an affine function of the STEP COUNT built from class
//! constants (rank.rs), blind to durations, instruments and `deps`; placement is argmin
//! free_at, i.e. fcfs's. It ranked a 600-min one-step experiment last.

use crate::harness::{chain, file, run, run_with, Run, SEED};
use serde_json::{json, Value};

/// Store, one 10-min centrifuge, two 300-min shakers (Multi/Long), one imager. 1 min.
const LAB: &str = r#"
[lab]
name = "one centrifuge, two shakers"
[transit]
within_bench = 1.0
between_benches = 1.0
[[bench]]
name = "A"
instruments = [
  { name = "Store",   capacity = "storage", processing_time = 2.0 },
  { name = "Centrifuge", capacity = "multi",  duration = "short", processing_time = 10.0 },
  { name = "Shaker1", capacity = "multi",  duration = "long",  processing_time = 300.0 },
  { name = "Shaker2", capacity = "multi",  duration = "long",  processing_time = 300.0 },
  { name = "Imager",  capacity = "single", duration = "long",  processing_time = 5.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// Experiment 0 of every queue scenario: one 100-min spin step at t=0 that holds the
/// centrifuge while the others arrive, so they are ALL waiting when it frees.
fn blocker() -> Value {
    chain(0.0, &[("Multi/Short", 100.0)])
}

/// Runs `rest` behind the blocker and returns the run plus the experiment that got the
/// centrifuge first after the blocker, after asserting that the scenario holds: the centrifuge
/// serves one plate at a time and every other experiment reached it before it freed.
fn next_after_blocker(rest: Vec<Value>) -> (Run, usize) {
    let n = rest.len();
    let r = run_with("heft", LAB, &file([vec![blocker()], rest].concat()), SEED, |p, _| p.storage_capacity = 100);
    let v = r.at("Centrifuge");
    assert_eq!(v[0].experiment_id, 0, "precondition: the blocker takes the idle centrifuge first");
    let serial = v.windows(2).all(|w| w[1].experiment_id == w[0].experiment_id || w[1].start >= w[0].end);
    assert!(serial, "precondition: the centrifuge serves one experiment at a time");
    for x in 1..=n {
        let first = r.at("Centrifuge").into_iter().find(|w| w.experiment_id == x).expect("visits the centrifuge").arrive;
        assert!(first < v[0].end, "precondition: exp {x} is waiting at the centrifuge when the blocker leaves at {}", v[0].end);
    }
    let next = v[1].experiment_id;
    (r, next)
}

/// rank_u from declared minutes, and the critical path first whatever the arrival order.
///
/// Scenario: behind the blocker, exp 1 (t=1) is a 3-step chain of 5-min Multi/Short steps, exp 2
/// (t=2) a 2-step chain of 5-min steps, exp 3 (t=3, the LAST to arrive) one 600-min step.
/// By hand, with 1-min hops, a ~4-min retrieve, the 5-min read and a ~2-min return:
/// rank_u(exp 3's step) = 600 + 1 + 5 + 1 + 2 = 609; exp 1's first step = 3*(5+1) + 5 + 1 + 2
/// = 26; exp 2's = 2*(5+1) + 8 = 20. HEFT serves exp 3 first when the centrifuge frees at ~103.
/// FIFO would serve exp 1, and so does a rank that counts steps. Today: exp 1.
#[test]
fn heft_serves_the_largest_upward_rank_first_even_when_it_arrived_last() {
    let five = |k: usize| vec![("Multi/Short", 5.0); k];
    let rest = vec![chain(1.0, &five(3)), chain(2.0, &five(2)), chain(3.0, &[("Multi/Short", 600.0)])];
    let (_, next) = next_after_blocker(rest);
    assert_eq!(next, 3, "HEFT (Topcuoglu 2002) / CP: the step with the largest upward rank (609 vs 26, 20) goes first");
}

/// rank_u from the INSTRUMENT's own time when the file declares none (mean_w over the
/// instruments of the step's class).
///
/// Scenario: behind the blocker, exp 1 (t=1) runs spin -> spin; exp 2 (t=1) runs spin
/// -> Multi/Long. No step declares a duration, so the centrifuge takes 10 min and a shaker 300.
/// By hand: rank_u(exp 2's spin) = 10 + 1 + 300 + 1 + 5 + 1 + 2 = 320; rank_u(exp 1's) =
/// 10 + 1 + 10 + 1 + 5 + 1 + 2 = 30. HEFT serves exp 2 first. Both have 2 steps and exp 1 is
/// older, so FIFO and a step-count rank serve exp 1. Today: exp 1.
#[test]
fn heft_ranks_on_the_instruments_own_minutes_when_none_are_declared() {
    let rest = vec![chain(1.0, &[("Multi/Short", 0.0), ("Multi/Short", 0.0)]), chain(1.0, &[("Multi/Short", 0.0), ("Multi/Long", 0.0)])];
    let (r, next) = next_after_blocker(rest);
    let shake = r.of(2).into_iter().find(|v| v.instrument.as_deref().is_some_and(|n| n.starts_with("Shaker"))).expect("shakes");
    assert_eq!(shake.end - shake.start, 300.0, "precondition: an undeclared Multi/Long step takes the shaker's 300 min");
    assert_eq!(next, 2, "HEFT: mean_w is the instruments' own time, so rank 320 beats rank 30");
}

/// One step of a declared DAG.
fn step(kind: &str, samples: &[u32], deps: &[usize], minutes: f64) -> Value {
    json!({ "kind": kind, "samples": samples, "deps": deps, "duration": minutes })
}

/// rank_u takes the MAX over successors: the longest branch of the real DAG, not the sum of
/// its work and not its step count.
///
/// Scenario: behind the blocker, exp 1 (t=1, two plates) runs a 5-min Multi/Short step on both,
/// then two PARALLEL 200-min Multi/Long branches, one per plate (3 steps, 405 min of work).
/// Exp 2 (t=1, one plate) runs a 5-min Multi/Short step then one 300-min Multi/Long (2 steps,
/// 305 min). By hand: rank_u(exp 1's spin) = 5 + 1 + max(200, 200) + 1 + 5 + 1 + 2 = 215;
/// rank_u(exp 2's) = 5 + 1 + 300 + 9 = 315. HEFT serves exp 2 first. FIFO, step count (3 > 2)
/// and total work (405 > 305) all serve exp 1. Assumes Q5/Q8 do not make a 2-plate
/// experiment's rank a sum over plates (rank_u is per task). Today: exp 1.
#[test]
fn heft_upward_rank_follows_the_longest_branch_of_the_dag() {
    let wide = json!({ "samples": 2, "submit_time": 1.0, "steps": [
        step("Multi/Short", &[0, 1], &[], 5.0), step("Multi/Long", &[0], &[0], 200.0), step("Multi/Long", &[1], &[0], 200.0) ] });
    let deep = chain(1.0, &[("Multi/Short", 5.0), ("Multi/Long", 300.0)]);
    let (r, next) = next_after_blocker(vec![wide, deep]);
    let shakes: Vec<_> = r.of(1).into_iter().filter(|v| v.end - v.start == 200.0).collect();
    assert_eq!(shakes.len(), 2, "precondition: exp 1 runs both 200-min branches");
    assert_eq!(next, 2, "HEFT: rank_u = w + max over successors, so the 300-min chain (315) beats the wide DAG (215)");
}

/// HEFT phase 2: each task goes to the processor of minimum EFT = EST + w(task, processor).
///
/// Scenario: Store, SlowSpin (100 min), FastSpin (10 min), imager; one experiment with
/// one spin step and no declared duration. By hand: the plate reaches either at 5; EFT(Fast)
/// = 15, EFT(Slow) = 105, so FastSpin in BOTH file orders. Today: by file order.
#[test]
fn heft_places_a_step_on_the_earliest_finishing_instrument_in_either_file_order() {
    for slow_first in [false, true] {
        let r = run("heft", &super::slow_fast(slow_first), &file(vec![chain(0.0, &[("Multi/Short", 0.0)])]));
        assert_eq!(r.of(0)[1].start, 5.0, "precondition: both centrifuges idle, the plate arrives at 5");
        assert_eq!(r.path(0)[1], "FastSpin", "HEFT: minimum EFT = 5 + 10 = 15 < 105; slow listed first: {slow_first}");
    }
}
