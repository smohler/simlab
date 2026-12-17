//! The pin that makes the transport-port refactor (S-04..S-16) provable.
//!
//! `crates/engine/src/transport/` moves every device visit behind a `Devices` port, one
//! call site at a time, across 6 files. Each of those steps claims to be
//! behaviour-preserving. This test is the only thing that can call the claim
//! false: it records the engine's whole scalar output for fixed configs and
//! fixed seeds, and any change in who visits what moves at least one number by
//! orders of magnitude more than the tolerance.
//!
//! Originally recorded from `b11e690`, before a line of the port existed, and green through
//! all of S-04..S-16 plus E2 — which is the point. **Re-recorded once, at S-92**, which
//! replaced `engine::experiment_seed`'s `seed + id` with a salted hash: run `s` and run
//! `s+1` had been sharing 899 of 900 streams, and the four recordings below said so
//! themselves — `failures` was 18 in every one of them. Every rng-dependent metric moved by
//! construction. The per-metric before/after is written into the S-92 entry.
//!
//! **Re-recorded again at S-139**, which made a single-sample instrument reserve the interval
//! it is held for instead of peeking at it. Before, five walk sites booked nothing, so up to 7
//! dots occupied one instrument at once; now they queue. All four cases move the same four
//! fields and no others, and in each case `avg_time` and `avg_idle` move by the SAME amount to
//! 10 dp — the entire delta is waiting, which is the signature of a pure rebooking:
//!
//! (Its per-field table is in this file's history: `git log -p tests/it/cli/defaultrun.rs`.)
//!
//! Every int (completed, rerouted, failures, visits, instruments) and `exec_eff`,
//! `avg_backlog`, `complexity` and `sim_span` are byte-identical: no work was invented or
//! dropped. `exec_eff` holds because `compute_dot_overhead` deducts idle from both of its
//! terms, so it cannot see queueing at all; `system_eff` moves only because utilization does.
//!
//! **Re-recorded at rebuild slice 1**, licensed by the plan (ENGINE_PLAN §5, slice 1: the
//! default rule's baselines move). The default rule changed from `greedy` to `fcfs`, so
//! `Parameters::default()` measures a different rule; nothing in fcfs's code moved. Two
//! causes are visible and the `random` column separates them (the renamed greedy, measured
//! at the same seed): greedy's pick drew from each experiment's walk rng, so it also changed
//! the WORKLOAD (audit P14). Visits, failures and complexity now agree between random and
//! fcfs to the last digit, because random draws from its own salted stream; the remaining
//! fcfs-vs-random gap is routing alone.
//!
//! `rerouted` equals `failures` in every column. `total`, `completed`, `experiments`,
//! `instruments` and `avg_backlog` are unchanged.
//!
//! **Re-recorded at rebuild slice 2**, licensed by the plan (ENGINE_PLAN §5, slice 2: every
//! generated run moves). `arrivals::invert_cdf` snapped every arrival onto a 10080/2049-min
//! grid (audit P11); it now interpolates inside the CDF cell, so arrivals move by up to one
//! grid step (< 4.92 min) and stop sharing instants. Placement only: the walk rng is untouched,
//! so every int and `complexity` are byte-identical and only timing moves. The last arrival
//! now sits at T⁻ (fraction 1.0, 10080) instead of grid point 2048 (10075.08): +4.92 of the
//! default `sim_span`'s +8.42.
//!
//! **Re-recorded at rebuild slice 4**, licensed by the plan (ENGINE_PLAN §5, slice 4: baselines
//! "everything"). Two causes, separated by a middle column measured with measurement put back
//! on a random station drawn from the walk rng (a temporary edit, reverted):
//!
//! 1. **Every plan is drawn at arrival** from its own `PLAN_SEED_SALT` stream: each step's class
//!    (count-weighted, as before), the measured plates, the trashed plates and the storage
//!    minutes. They used to be drawn from each experiment's walk rng as it walked, so a
//!    different realization is drawn: visits, failures and `complexity` move with it, and the
//!    timing in column 2 moves as another draw of the same week would.
//! 2. **Measurement is routed by the rule** (fcfs: the earliest-free station) instead of a
//!    random station. At 100 instruments nothing contends for a measurement station that fcfs
//!    picks, so the remaining waiting goes: `avg_idle` 2.74 -> 0.06, and `avg_time` falls by
//!    the same 2.68 to 2 dp. `exec_eff` deducts idle from both of its terms, so it barely moves.
//!
//! | case      | field      | before (51b936b) | plan at arrival  | after (rule measures) |
//! |-----------|------------|------------------|------------------|-----------------------|
//! | default42 | visits     | 3422             | 3425             | 3425                  |
//! | default42 | failures   | 14               | 15               | 15                    |
//! | default42 | complexity | 3.8022222222     | 3.8055555556     | 3.8055555556          |
//! | default42 | avg_time   | 73.2928175078    | 72.6736946775    | 69.9868654839         |
//! | default42 | avg_idle   | 3.4905952856     | 2.7386946775     | 0.0579765950          |
//! | default42 | exec_eff   | 93.1128127760    | –                | 93.0803696154         |
//! | default42 | utilization| 5.7674308305     | 5.7745282363     | 5.7745135469          |
//! | default42 | system_eff | 23.1737288134    | –                | 23.1839137183         |
//! | large42   | visits     | 3413             | 3417             | 3417                  |
//! | large42   | failures   | 19               | 15               | 15                    |
//! | large42   | complexity | 3.7922222222     | 3.7966666667     | 3.7966666667          |
//! | large42   | avg_time   | 69.2021299882    | 69.2154541223    | 68.2513257462         |
//! | large42   | avg_idle   | 1.1287966548     | 0.9943430112     | 0.0918813018          |
//! | large42   | exec_eff   | 92.8686470771    | –                | 92.9025929372         |
//! | large42   | utilization| 2.6062846475     | 2.6029166221     | 2.6025314828          |
//! | large42   | system_eff | 15.5577032081    | –                | 15.5493383444         |
//! | large42   | sim_span   | 10120.2506539107 | –                | 10151.0138259854      |
//!
//! `rerouted` equals `failures` in every column; `total`, `completed`, `experiments`,
//! `instruments` and `avg_backlog` are unchanged, and the default `sim_span` (10158, the last
//! arrival's T⁻ plus its walk) is too. The large `sim_span` moves because the last experiment's
//! plan differs. A dash: not measured in the middle run.
//!
//! **Re-recorded at rebuild slice 5b**, licensed by the plan (ENGINE_PLAN §5, slice 5b: baselines
//! "everything"). `engine::run` now drives the event core: per-instrument queues served in
//! simulated time, nothing booked ahead of the clock, routing when a step is ready (fcfs: earliest
//! start, counting the transit there and the work queued or already on its way), and the storage
//! gate admitting per plate when a slot frees. Four causes, each visible in a field:
//!
//! 1. **Failures draw from each experiment's own failure stream** (`FAIL_SEED_SALT`), at a
//!    processing service only, instead of the walk rng: a different realization, `failures`
//!    and `rerouted` 15 -> 20.
//! 2. **The storage robot serves one plate at a time, in simulated time**, and a plate's return
//!    queues behind other plates' retrievals and returns: the waiting the old walk's booking
//!    hid at storage appears, `avg_idle` 0.06 -> 0.77 (default) and 0.09 -> 0.86 (large).
//! 3. **No visit is booked ahead**, so a step no longer waits behind a later booking and transit
//!    is priced into routing: `avg_time` falls although idle rises.
//! 4. **`exec_eff` deducts a converging plate's sync wait** (Q8: recorded apart from transit) and
//!    keeps a failure-moved job's earlier wait as waiting: 93.08 -> 96.16 and 92.90 -> 96.97.
//!
//! `visits` and `complexity` are unchanged: at 100 and 216 instruments no consecutive steps meet
//! a busy instrument, so no plate parks (Q3; `cli::portequiv` shows parks under contention).
//!
//! (Its per-field table is in this file's history: `git log -p tests/it/cli/defaultrun.rs`.)
//!
//! `total`, `completed`, `experiments`, `visits`, `instruments`, `avg_backlog` and `complexity`
//! are unchanged.
//!
//! **Re-recorded at rebuild slice 12**, licensed by the deferred item slice 10 left for it:
//! `paths/plan/draw.rs` no longer draws and discards one step weight per step (the weight was
//! deleted in slice 10, but its draw sat in the plan stream, so every later plan draw followed
//! it). Removing the draw shifts the plan stream, so every generated week is a different draw
//! of the same distribution; nothing else changed (the Q3 park metric rulings of this slice move
//! only `cli::portequiv`, because no plate parks at 100 or 216 instruments; checked by running
//! this file with the draw still in).
//!
//! | case      | field      | before (5b)      | after (12)       |
//! |-----------|------------|------------------|------------------|
//! | default42 | visits     | 3425             | 3413             |
//! | default42 | avg_time   | 68.5155997187    | 68.8870242870    |
//! | default42 | avg_idle   | 0.7683774965     | 0.7736909537     |
//! | default42 | exec_eff   | 96.1590225908    | 96.2609707101    |
//! | default42 | utilization| 5.7771926969     | 5.8140637754     |
//! | default42 | system_eff | 23.5696670120    | 23.6572911127    |
//! | default42 | complexity | 3.8055555556     | 3.7922222222     |
//! | large42   | visits     | 3417             | 3414             |
//! | large42   | avg_time   | 66.1989003498    | 66.6544876155    |
//! | large42   | avg_idle   | 0.8627892387     | 0.8289320599     |
//! | large42   | exec_eff   | 96.9738921965    | 96.9751949179    |
//! | large42   | utilization| 2.6036723462     | 2.6243536194     |
//! | large42   | system_eff | 15.8898785841    | 15.9529684940    |
//! | large42   | complexity | 3.7966666667     | 3.7933333333     |
//! | large42   | sim_span   | 10146.5138259854 | 10138.5000000000 |
//!
//! Every field that moved is in the table; `default42`'s `sim_span` (10153) and all the integer
//! fields other than `visits` are unchanged.
//!
//! **Re-recorded at the execution-efficiency ruling (2026-11-29)**: executing means started, so
//! a wait after the first plate start is overhead. Only `exec_eff` and `system_eff` moved
//! (96.26 -> 95.27, 96.98 -> 95.92); the before/after is in this file's history.
//!
//! **Re-recorded at slice 1-workload**, licensed by its purpose: a generated plan is a function
//! of the parameters and the seed only. Each step's class is now drawn from
//! `Parameters::class_mix` (default 1:1:1) with one f64 of the plan rng, where it was weighted
//! by the facility's instrument counts: a different realization, and both cases now agree on
//! visits (3430) and complexity because the two labs draw the SAME plans.
//! Before -> after, default42: visits 3413 -> 3430, avg_time 68.8870242870 -> 69.2703833261,
//! avg_idle 0.7736909537 -> 0.8776055483, exec_eff 95.2672626869 -> 95.0662984339, utilization
//! 5.8140637754 -> 5.8455436521, system_eff 23.5348664957 -> 23.5735910998, complexity
//! 3.7922222222 -> 3.8111111111, sim_span 10153 -> 10130.2506539107. large42: visits 3414 ->
//! 3430, avg_time 66.6544876155 -> 68.7176652589, avg_idle 0.8289320599 -> 0.9343319255,
//! exec_eff 95.9196201042 -> 95.8203653033, utilization 2.6243536194 -> 2.7062407118,
//! system_eff 15.8659069135 -> 16.1031976205, complexity 3.7933333333 -> 3.8111111111,
//! sim_span 10138.5 -> 10130.2506539107. Other integers and `avg_backlog` are unchanged.
//! **Never re-record a value to make a failure go away** — that inverts the test. Same rule
//! as `tests/baseline.txt` and `tests/capacityfit.rs`: these are history, not an
//! expectation, and a failure means a rewrite changed behaviour.
//!
//! Two of the recorded numbers once looked wrong against targets the project notes stated
//! (since removed: simlab measures and does not grade) — `facility_utilization` 5.46%
//! against 40-70%, `avg_complexity` 3.79 against "simple 4-8". They are recorded as
//! found, on purpose. This file pins what the engine DOES; whether that is what it SHOULD
//! do is a different question and moving these numbers to answer it must be a deliberate,
//! separately-argued change, not a side effect of a port.
//!
//! Floats compare within `TOL` relative, not exactly: a pure move leaves the bit
//! pattern alone, but one legitimate reassociation of a sum should not fail the
//! suite, and no real reordering of visits hides under 1e-9.

use simlab::parameters::Parameters;
use simlab::{demand, engine, graph, scheduler};

/// Relative tolerance. Real behaviour change is never this small.
const TOL: f64 = 1e-9;

const INT_KEYS: [&str; 7] =
    ["total", "completed", "rerouted", "experiments", "failures", "visits", "instruments"];
const FLOAT_KEYS: [&str; 8] = [
    "avg_time",
    "avg_idle",
    "avg_backlog",
    "exec_eff",
    "utilization",
    "system_eff",
    "complexity",
    "sim_span",
];

/// One run's whole observable surface. Arrays rather than named fields so the
/// dump, the comparison and the recorded constants are each one short loop.
#[derive(Debug, Clone, PartialEq)]
struct Scalars {
    ints: [usize; 7],
    floats: [f64; 8],
}

fn measure(p: &Parameters, seed: u64) -> Scalars {
    let g = graph::Graph::build(p);
    let ev = demand::generate(p, seed);
    let s = scheduler::from_name(&p.scheduler_type);
    scalars(&engine::run(&g, p, &ev, seed, &*s))
}

fn scalars(r: &engine::Results) -> Scalars {
    let visits = r
        .experiments
        .iter()
        .map(|e| e.path.dots.iter().map(|d| d.steps.len()).sum::<usize>())
        .sum();
    Scalars {
        ints: [r.total, r.completed, r.rerouted, r.experiments.len(), r.failures.len(), visits, r.total_instruments],
        floats: [
            r.avg_time,
            r.avg_idle_time,
            r.avg_backlog_time,
            r.execution_efficiency,
            r.facility_utilization,
            r.system_efficiency,
            r.avg_complexity,
            r.sim_span,
        ],
    }
}

/// `key=value` per line, the shape `tests/baseline.txt` uses, so a re-record
/// argument is made from copied output rather than retyped numbers.
fn dump(label: &str, s: &Scalars) {
    for (k, v) in INT_KEYS.iter().zip(s.ints) {
        println!("{label}.{k}={v}");
    }
    for (k, v) in FLOAT_KEYS.iter().zip(s.floats) {
        println!("{label}.{k}={v:.10}");
    }
}

/// Compare against the recording, reporting EVERY drift before failing: one
/// assertion per field would name only the first, and a port that broke three
/// things should say so once.
fn expect(label: &str, got: &Scalars, want: &Scalars) {
    dump(label, got);
    let mut bad = Vec::new();
    for (i, k) in INT_KEYS.iter().enumerate() {
        if got.ints[i] != want.ints[i] {
            bad.push(format!("{label}.{k}: {} != recorded {}", got.ints[i], want.ints[i]));
        }
    }
    for (i, k) in FLOAT_KEYS.iter().enumerate() {
        if drifted(got.floats[i], want.floats[i]) {
            bad.push(format!("{label}.{k}: {:.10} != recorded {:.10}", got.floats[i], want.floats[i]));
        }
    }
    assert!(bad.is_empty(), "behaviour changed, {} field(s):\n  {}", bad.len(), bad.join("\n  "));
}

fn drifted(got: f64, want: f64) -> bool {
    (got - want).abs() > TOL * want.abs().max(1.0)
}

/// The default config at seed 42 — the run `cargo run --bin simlab -- -s 42`
/// prints, and the one every earlier session eyeballed through `/tmp/mem.txt`.
const DEFAULT_S42: Scalars = Scalars {
    ints: [900, 900, 20, 900, 20, 3430, 100],
    floats: [
        69.2703833261,
        0.8776055483,
        0.0,
        95.0662984339,
        5.8455436521,
        23.5735910998,
        3.8111111111,
        10130.2506539107,
    ],
};

/// The large standard facility (`FacilitySize::Large`, 12x18 = 216 instruments)
/// at the same demand. Present because the default config is ONE code path: at
/// 100 instruments the queue barely contends, so a port bug in the
/// wait-for-a-busy-node branch can hide. Recorded, then asserted.
const LARGE_S42: Scalars = Scalars {
    ints: [900, 900, 20, 900, 20, 3430, 216],
    floats: [
        68.7176652589,
        0.9343319255,
        0.0,
        95.8203653033,
        2.7062407118,
        16.1031976205,
        3.8111111111,
        10130.2506539107,
    ],
};

// Seeds 17 and 71 of the default config were recorded here too and were deleted in
// the merge into `it`: seed 42 plus the large facility pin two code paths, and
// `cli::portequiv` pins a contended third.
fn large() -> Parameters {
    Parameters { bpa_num: 12, ipb_num: 18, ..crate::harness::round_the_clock() }
}

#[test]
fn the_default_run_is_unchanged() {
    expect("default.s42", &measure(&crate::harness::round_the_clock(), 42), &DEFAULT_S42);
}

#[test]
fn the_large_facility_run_is_unchanged() {
    expect("large.s42", &measure(&large(), 42), &LARGE_S42);
}
