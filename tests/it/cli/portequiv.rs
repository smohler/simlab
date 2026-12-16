//! GATE E2 (S-109): the submit/complete port moved no number.
//!
//! E2 turned `Devices::dispatch` inside out — `submit` returns a `Ticket`,
//! `next_completion` pops the earliest departure off a heap, and `transport::settle`
//! composes the two for the still-sequential walk. Every one of those steps claims to
//! be a refactor. This is what can call the claim false.
//!
//! Measured round the clock, the configuration it was recorded on (`crate::harness::round_the_clock()`),
//! since the default hours became a working day; nothing was re-recorded.
//!
//! Originally recorded from `f8c6a5f`, the commit before S-89 added a line of the new
//! port, and green across all of E2 — the gate did its job. **Re-recorded once, at S-92**,
//! which replaced `experiment_seed`'s `seed + id` with a salted hash and so moved every
//! rng-dependent metric by construction. The per-metric before/after is written into the
//! S-92 entry; S-92 is the only task licensed to move a baseline.
//!
//! **Re-recorded again at S-139**, which made every held visit reserve its interval instead
//! of peeking at it. This is the fixture that shows the size of it: 18 instruments contend,
//! so the double-booking was carrying most of the load. Five fields move per seed and no
//! others, and in all five `avg_time` and `avg_idle` move by the SAME amount to 10 dp, so
//! the whole delta is waiting rather than work:
//!
//! | seed | avg_time            | delta    | utilization       | sim_span              |
//! |------|---------------------|----------|-------------------|-----------------------|
//! | 42   | 85.4142 -> 608.6175  | +523.203 | 23.3224 -> 28.7978 | 10133.40 -> 11185.76  |
//! | 17   | 89.3053 -> 567.2279  | +477.923 | 24.0734 -> 30.0043 | 10136.58 -> 11027.13  |
//! | 71   | 81.0167 -> 429.4034  | +348.387 | 23.3182 -> 29.1158 | 10150.08 -> 10929.02  |
//! | 5    | 89.1944 -> 637.0491  | +547.855 | 23.9561 -> 30.6230 | 10140.48 -> 10716.41  |
//! | 2024 | 85.2646 -> 443.1354  | +357.871 | 24.0254 -> 28.5640 | 10151.58 -> 11208.91  |
//!
//! Utilization RISING is the fix's own signature, not a coincidence: `occupancy.rs` merges a
//! node's intervals, so two dots that overlapped on one instrument counted once and now
//! occupy two disjoint intervals. `visits`, `rerouted`, `failures`, `complexity` and
//! `exec_eff` are byte-identical in all five — the work is the same work, later.
//!
//! **Re-recorded at rebuild slice 1**, licensed (ENGINE_PLAN §5 slice 1), for the reason
//! `cli::defaultrun` gives: the default rule is now fcfs, not greedy, and greedy's pick had
//! been drawing from the walk rng (audit P14). `random` (the renamed greedy) is shown to
//! separate the two causes: its visits, failures and complexity equal fcfs's exactly.
//!
//! | field      | before (greedy)  | random (renamed) | after (fcfs)     |
//! |------------|------------------|------------------|------------------|
//! | rerouted   | 21               | 15               | 15               |
//! | failures   | 21               | 15               | 15               |
//! | visits     | 3414             | 3420             | 3420             |
//! | complexity | 3.7933333333     | 3.8000000000     | 3.8000000000     |
//! | avg_time   | 608.6174703107   | 445.9196599967   | 381.8246299008   |
//! | avg_idle   | 540.3685814218   | 377.0507711079   | 312.9018521230   |
//! | exec_eff   | 94.2692491309    | 94.3878640487    | 94.3048076186    |
//! | utilization| 28.7977799660    | 30.8863831924    | 31.3006445416    |
//! | system_eff | 52.1032157744    | 53.9935157007    | 54.3304818848    |
//! | sim_span   | 11185.7584187409 | 10537.1947291362 | 10397.9311859444 |
//!
//! **Re-recorded at rebuild slice 2**, licensed (ENGINE_PLAN §5 slice 2: every generated run
//! moves), for the reason `cli::defaultrun` gives: arrivals no longer snap to the
//! 10080/2049-min grid (audit P11). Every count and `complexity` are byte-identical; only
//! timing moves, and contention is what makes it visible here.
//!
//! | field      | before (grid)    | after (interpolated) |
//! |------------|------------------|----------------------|
//! | avg_time   | 381.8246299008   | 384.0799650288       |
//! | avg_idle   | 312.9018521230   | 315.2055205843       |
//! | exec_eff   | 94.3048076186    | 94.3556696339        |
//! | utilization| 31.3006445416    | 31.2704146170        |
//! | system_eff | 54.3304818848    | 54.3188817164        |
//! | sim_span   | 10397.9311859444 | 10406.3840148518     |
//!
//! **Re-recorded at rebuild slice 4**, licensed (ENGINE_PLAN §5 slice 4: baselines
//! "everything"), for the two reasons `cli::defaultrun` gives: every plan is drawn at arrival
//! from its own stream, and measurement is routed by the rule rather than to a random station.
//! The middle column puts measurement back on a random station (a temporary edit, reverted),
//! which separates them. Here both ADD waiting, unlike the uncontended default: a different
//! draw of the week on 18 instruments moves `avg_time` by as much as the five seeds S-139
//! recorded spread (429-637), and fcfs's earliest-free pick reads each station's last booking,
//! so under contention it queues measurements behind the furthest booking where a random pick
//! sometimes landed in a gap the interval calendar could fill. `visits` (3600 less the 180
//! trashed plates), `failures` and `complexity` are equal before and after by coincidence of
//! the draw (180 is the binomial mean), not because the draws are the same.
//!
//! | field      | before (51b936b) | plan at arrival | after (rule measures) |
//! |------------|------------------|-----------------|-----------------------|
//! | avg_time   | 384.0799650288   | 491.0642744186  | 538.1399830319        |
//! | avg_idle   | 315.2055205843   | –               | 468.4310941430        |
//! | exec_eff   | 94.3556696339    | –               | 94.2909241484         |
//! | utilization| 31.2704146170    | –               | 31.0772526290         |
//! | system_eff | 54.3188817164    | –               | 54.1322719861         |
//! | sim_span   | 10406.3840148518 | –               | 10586.3757440621      |
//!
//! **Re-recorded at rebuild slice 5b**, licensed (ENGINE_PLAN §5, slice 5b: baselines
//! "everything"), for the reasons `cli::defaultrun` gives (the event core; failures from each
//! experiment's own stream; the storage robot in simulated time; `exec_eff` deducting sync
//! waits). Two more show only here, under contention:
//!
//! - **Q3 parks.** When a plate's next step falls on the instrument it is on and others wait
//!   there, it passes back through its own storage node: 87 extra storage visits, so `visits`
//!   3420 -> 3507 and `complexity` (visits per experiment) 3.800 -> 3.897. The plan's own visits
//!   are unchanged; the extra ones are the schedule's.
//! - **`rerouted` counts every experiment a failure moved**: the failed service's, and each one
//!   whose waiting entry was drained from the failed instrument and routed again. The old walk
//!   counted only the first, so `rerouted` equalled `failures`; now 92 experiments of 20 failures.
//!
//! | field      | before (slice 4)  | after (5b)        |
//! |------------|-------------------|-------------------|
//! | rerouted   | 15                | 92                |
//! | failures   | 15                | 20                |
//! | visits     | 3420              | 3507              |
//! | avg_time   | 538.1399830319    | 559.7033308168    |
//! | avg_idle   | 468.4310941430    | 489.6199974835    |
//! | exec_eff   | 94.2909241484     | 94.6596430546     |
//! | utilization| 31.0772526290     | 31.4144352765     |
//! | system_eff | 54.1322719861     | 54.5314517507     |
//! | complexity | 3.8000000000      | 3.8966666667      |
//! | sim_span   | 10586.3757440621  | 10549.9071842416  |
//!
//! `total`, `completed` and `avg_backlog` are unchanged.
//!
//! **Re-recorded at rebuild slice 12**, for two licensed reasons, shown separately.
//!
//! 1. **User ruling: a Q3 park is overhead, not work.** `complexity` counts the plan's own
//!    visits only (the 87 parks of slice 5b no longer count: 3.897 -> 3.800), and `exec_eff`
//!    counts a park's storage minutes against efficiency like transit instead of as processing
//!    (94.66 -> 94.08). `visits` here counts every visit and is unchanged by this ruling.
//! 2. **The step-weight draw is gone from the plan stream** (deferred from slice 10; see
//!    `cli::defaultrun`): a different draw of the week.
//!
//! | field      | before (5b)      | parks ruling only | after (12, both) |
//! |------------|------------------|-------------------|------------------|
//! | rerouted   | 92               | 92                | 87               |
//! | visits     | 3507             | 3507              | 3489             |
//! | avg_time   | 559.7033308168   | 559.7033308168    | 533.9064386787   |
//! | avg_idle   | 489.6199974835   | 489.6199974835    | 464.6469942343   |
//! | exec_eff   | 94.6596430546    | 94.0786464523     | 94.2742110530    |
//! | utilization| 31.4144352765    | 31.4144352765     | 31.3057640333    |
//! | system_eff | 54.5314517507    | 54.3638441418     | 54.3261097968    |
//! | complexity | 3.8966666667     | 3.8000000000      | 3.7900000000     |
//! | sim_span   | 10549.9071842416 | 10549.9071842416  | 10478.8552254639 |
//!
//! `total`, `completed`, `failures` and `avg_backlog` are unchanged.
//!
//! **Re-recorded at the execution-efficiency ruling (2026-11-29)**, a user ruling: executing
//! means STARTED, so `exec_eff`'s clock runs from the experiment's first plate start and the
//! ~465 min each experiment here waits for a turn mid-experiment is overhead (it was deducted
//! from both terms, which is how this contended run scored 94%). Only `exec_eff` and
//! `system_eff` move; every other field is byte-identical.
//!
//! | field      | before           | after            |
//! |------------|------------------|------------------|
//! | exec_eff   | 94.2742110530    | 25.8142179638    |
//! | system_eff | 54.3261097968    | 28.4276945298    |
//!
//! **Re-recorded at slice 1-workload**: a generated plan is a function of the parameters and
//! the seed only (`Parameters::class_mix`, default 1:1:1, one f64 of the plan rng), where the
//! step classes were weighted by this 18-instrument facility's own counts. This week is now the
//! SAME week `cli::defaultrun` runs at 100 instruments (visits 3430 there, complexity 3.8111),
//! plus this lab's own parks. A different realization, so contention figures move.
//!
//! | field      | before           | after            |
//! |------------|------------------|------------------|
//! | rerouted   | 87               | 126              |
//! | visits     | 3489             | 3497             |
//! | avg_time   | 533.9064386787   | 476.5856109658   |
//! | avg_idle   | 464.6469942343   | 406.7183887435   |
//! | exec_eff   | 25.8142179638    | 30.7239403856    |
//! | utilization| 31.3057640333    | 31.0940023963    |
//! | system_eff | 28.4276945298    | 30.9084175586    |
//! | complexity | 3.7900000000     | 3.8111111111     |
//! | sim_span   | 10478.8552254639 | 10639.8277453778 |
//!
//! `total`, `completed`, `failures` and `avg_backlog` are unchanged.
//!
//! **Never re-record a value to make a failure go away** — same rule as
//! `tests/defaultrun.rs`, `tests/baseline.txt` and `tests/capacityfit.rs`: a failure means
//! a rewrite changed behaviour.
//!
//! A CONTENDED facility on purpose, and this is why the gate is not just `defaultrun.rs`
//! with two more seeds: at the default 100 instruments the queue barely contends, so
//! nothing ever waits on a booked node. Here 900 experiments share 18 instruments, so the
//! wait-for-a-busy-node branch runs constantly — and that branch is exactly what a
//! departure-ordered completion heap could reorder. 5 seeds because one seed proves
//! determinism, not preservation.

use simlab::parameters::Parameters;
use simlab::{demand, engine, graph, scheduler};

/// Relative tolerance. Real behaviour change is never this small; one legitimate
/// reassociation of a sum is.
const TOL: f64 = 1e-9;

const KEYS: [&str; 13] = [
    "total",
    "completed",
    "rerouted",
    "failures",
    "visits",
    "avg_time",
    "avg_idle",
    "avg_backlog",
    "exec_eff",
    "utilization",
    "system_eff",
    "complexity",
    "sim_span",
];

/// The 5 ints then the 8 floats of `KEYS`, all as `f64` so the compare is one loop.
/// Counts are small integers and exact in `f64`, so nothing is lost by widening them.
type Scalars = [f64; 13];

/// 900 experiments over 3 benches x 6 instruments = 18 instruments.
fn contended() -> Parameters {
    Parameters { bpa_num: 3, ipb_num: 6, ..crate::harness::round_the_clock() }
}

fn measure(seed: u64) -> Scalars {
    let p = contended();
    let g = graph::Graph::build(&p);
    let ev = demand::generate(&p, seed);
    let s = scheduler::from_name(&p.scheduler_type);
    let r = engine::run(&g, &p, &ev, seed, &*s);
    let visits: usize = r
        .experiments
        .iter()
        .map(|e| e.path.dots.iter().map(|d| d.steps.len()).sum::<usize>())
        .sum();
    [
        r.total as f64,
        r.completed as f64,
        r.rerouted as f64,
        r.failures.len() as f64,
        visits as f64,
        r.avg_time,
        r.avg_idle_time,
        r.avg_backlog_time,
        r.execution_efficiency,
        r.facility_utilization,
        r.system_efficiency,
        r.avg_complexity,
        r.sim_span,
    ]
}

/// Report EVERY drift before failing: an inversion that moved three metrics should say
/// so once, not name only the first.
fn expect(seed: u64, want: &Scalars) {
    let got = measure(seed);
    let mut bad = Vec::new();
    for (i, k) in KEYS.iter().enumerate() {
        println!("s{seed}.{k}={:.10}", got[i]);
        if (got[i] - want[i]).abs() > TOL * want[i].abs().max(1.0) {
            bad.push(format!("s{seed}.{k}: {:.10} != recorded {:.10}", got[i], want[i]));
        }
    }
    assert!(bad.is_empty(), "the port moved {} metric(s):\n  {}", bad.len(), bad.join("\n  "));
}

const S42: Scalars = [
    900.0000000000,
    900.0000000000,
    126.0000000000,
    20.0000000000,
    3497.0000000000,
    476.5856109658,
    406.7183887435,
    0.0000000000,
    30.7239403856,
    31.0940023963,
    30.9084175586,
    3.8111111111,
    10639.8277453778,
];

// Seeds 17, 71, 5 and 2024 were recorded here too and were deleted in the merge into
// `it`: one contended seed pins the port, and `cli::defaultrun` pins a second config.
#[test]
fn the_contended_run_is_unchanged_at_seed_42() {
    expect(42, &S42);
}
