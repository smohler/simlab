//! The storage gate in simulated time (rebuild slice 5b; audit P8). Storage admission used to be
//! decided at the next ARRIVAL, not when a slot freed: the rule picked before the room check,
//! the admission clock jumped to the next submission, and the entry was back-dated by
//! `capacity::find_earliest_fit` against completed history alone. So a job could be picked
//! before it had arrived, an earlier waiter was entered retroactively, and storage overfilled.
//!
//! The event core's gate (`engine::core::gate`) is asked at every instant, after that instant's
//! events: an experiment enters only once it has arrived and its plates fit the free slots, and
//! a slot frees per plate, at that plate's return. A committed pick that does not fit blocks the
//! gate (head-of-line, no backfill, stated in the docs).
//!
//! Each scenario is one of the audit's four cases, under the rule the audit ran it with, on a
//! one-Store lab (zero transit, constant times). Every assertion is a physical property:
//! - **never over capacity**: the plates holding a slot (from their experiment's admission to the
//!   end of their own last visit, the return) never exceed the slots;
//! - **causal**: no experiment enters before it was submitted;
//! - **on time**: the waiter enters at the instant the slot it needs frees, because at that
//!   instant it is the only experiment waiting (so the assertion holds under any rule).
//!
//! Each test fails on the code before slice 5b (checked by running this file against `0509aaa`):
//! the old engine overfilled storage in all four, and admitted on the next arrival's clock.

use crate::harness::{chain, file, run_with, Run};

/// One Store (1 min), one Liquid handler, one incubator (5 min, also the measurement pool). The
/// bin is never visited: it is there because a lab without one is refused.
const LAB: &str = r#"
[lab]
name = "gate"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "A"
instruments = [
  { name = "Store",  capacity = "storage", processing_time = 1.0 },
  { name = "Liquid", capacity = "multi",  duration = "short", processing_time = 1.0 },
  { name = "Inc",    capacity = "single", duration = "long",  processing_time = 5.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// `rule` on `experiments` with `capacity` slots on the one Store.
fn gated(rule: &str, capacity: usize, experiments: Vec<serde_json::Value>) -> Run {
    run_with(rule, LAB, &file(experiments), 42, |p, _| p.storage_capacity = capacity)
}

/// The most plates holding a slot at once. A plate holds one from its experiment's admission to
/// the end of its own last visit (its return); a release and an admission at one instant are
/// applied release first, which is what lets the slot pass on at that instant.
fn peak_slots(r: &Run) -> i64 {
    let mut edges: Vec<(f64, i64)> = Vec::new();
    for o in &r.results.experiments {
        for d in &o.path.dots {
            edges.push((o.arrival, 1));
            edges.push((*d.departures.last().expect("a plate that visited nothing"), -1));
        }
    }
    edges.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    edges.iter().scan(0, |live, &(_, d)| { *live += d; Some(*live) }).max().unwrap_or(0)
}

/// Experiment `id`'s outcome.
fn outcome(r: &Run, id: usize) -> &simlab::engine::Outcome {
    r.results.experiments.iter().find(|o| o.path.experiment_id == id).unwrap_or_else(|| panic!("experiment {id} never finished"))
}

/// When `id` entered storage, and when its last plate left its last instrument.
fn stay(r: &Run, id: usize) -> (f64, f64) {
    let o = outcome(r, id);
    let last = o.path.dots.iter().map(|d| *d.departures.last().unwrap()).fold(f64::NEG_INFINITY, f64::max);
    (o.arrival, last)
}

fn assert_causal(r: &Run) {
    for o in &r.results.experiments {
        assert!(o.arrival >= o.requested, "E{} entered storage at {} before it was submitted at {}", o.path.experiment_id, o.arrival, o.requested);
    }
}

/// **hol** (fcfs, 2 slots). E0 at 0: one plate, five incubations of 100. E1 at 1: TWO plates,
/// one incubation of both. E2 at 2: one plate, one incubation.
///
/// **By hand:** E0 takes one slot at 0. E1 needs two and one is free, so it is the committed
/// head of the line and blocks; E2, behind it, waits too (no backfill). When E0's plate returns,
/// both slots are free and E1 enters at that instant; E2 enters when E1's first plate returns.
/// Admission is in submission order and never more than 2 plates hold slots.
///
/// **Before 5b:** E2 entered storage before E1, and 3 plates held slots at capacity 2.
#[test]
fn hol_a_committed_pick_that_does_not_fit_blocks_and_storage_never_overfills() {
    let experiments = vec![
        chain(0.0, &[("Single/Long", 100.0); 5]),
        serde_json::json!({ "samples": 2, "submit_time": 1.0, "steps": [{ "kind": "Single/Long", "samples": [0, 1], "deps": [], "duration": 100.0 }] }),
        chain(2.0, &[("Single/Long", 100.0)]),
    ];
    let r = gated("fcfs", 2, experiments);
    assert_causal(&r);
    assert!(peak_slots(&r) <= 2, "{} plates held slots at capacity 2", peak_slots(&r));
    let (e0, e1, e2) = (stay(&r, 0), stay(&r, 1), stay(&r, 2));
    assert_eq!(e1.0, e0.1, "E1 enters the instant E0's plate returns");
    assert!(e0.0 < e1.0 && e1.0 <= e2.0, "admission in submission order: {:?}", (e0.0, e1.0, e2.0));
    let first_back = outcome(&r, 1).path.dots.iter().map(|d| *d.departures.last().unwrap()).fold(f64::INFINITY, f64::min);
    assert_eq!(e2.0, first_back, "E2 enters the instant E1's first plate returns");
}

/// **retro** (edf, 1 slot). E0 at 0 (incubate 150, deadline 5000), E1 at 10 (incubate 100,
/// deadline 5000), E2 at 250 (incubate 100, deadline 400).
///
/// **By hand:** E0 holds the slot from 0 until its return, at about 160. E1 has waited since 10
/// and E2 does not exist yet, so E1 enters at that instant; E2, submitted at 250 with the
/// earlier deadline, waits for E1's return.
///
/// **Before 5b:** the admission clock jumped to E2's arrival at 250, edf picked E2 there, and E1
/// was entered retroactively, so two plates held the one slot.
#[test]
fn retro_a_waiter_enters_when_the_slot_frees_not_at_the_next_arrival() {
    let with = |mut e: serde_json::Value, d: f64| {
        e["deadline"] = d.into();
        e
    };
    let experiments = vec![
        with(chain(0.0, &[("Single/Long", 150.0)]), 5000.0),
        with(chain(10.0, &[("Single/Long", 100.0)]), 5000.0),
        with(chain(250.0, &[("Single/Long", 100.0)]), 400.0),
    ];
    let r = gated("edf", 1, experiments);
    assert_causal(&r);
    assert_eq!(peak_slots(&r), 1, "one slot, one plate in it at a time");
    let (e0, e1, e2) = (stay(&r, 0), stay(&r, 1), stay(&r, 2));
    assert!(e0.1 < 250.0, "precondition: E0 is back before E2 is submitted ({})", e0.1);
    assert_eq!(e1.0, e0.1, "E1 enters the instant E0 returns, before E2 exists");
    assert_eq!(e2.0, e1.1, "E2 enters the instant E1 returns");
}

/// **adm_700** (lcfs, 1 slot). E0 at 0: six incubations of 100. E1 at 1: one incubation. E2 at
/// 700: one incubation.
///
/// **By hand:** E0 returns at about 610. E1 is the only experiment waiting then (E2 is submitted
/// at 700), so whichever end of the backlog a rule takes, E1 enters at that instant.
///
/// **Before 5b:** the stack was consulted at 700, picked E2, and back-dated E1 over capacity.
#[test]
fn adm_700_a_job_submitted_after_the_slot_freed_is_not_picked_for_it() {
    let experiments = vec![chain(0.0, &[("Single/Long", 100.0); 6]), chain(1.0, &[("Single/Long", 100.0)]), chain(700.0, &[("Single/Long", 100.0)])];
    let r = gated("lcfs", 1, experiments);
    assert_causal(&r);
    assert_eq!(peak_slots(&r), 1, "one slot, one plate in it at a time");
    let (e0, e1, e2) = (stay(&r, 0), stay(&r, 1), stay(&r, 2));
    assert!(e0.1 < 700.0, "precondition: E0 is back before E2 is submitted ({})", e0.1);
    assert_eq!(e1.0, e0.1, "E1 enters the instant E0 returns");
    assert_eq!(e2.0, e1.1.max(700.0), "E2 enters when it exists and the slot is free");
}

/// **wc** (sjf, 1 slot). E0 at 0: incubate 300. E1 at 10: three incubations of 40. E2 at 400:
/// incubate 10, the shortest job.
///
/// **By hand:** E0 returns at about 310. E1 has waited since 10 and E2 does not exist until 400,
/// so E1 enters at that instant; E2 enters after E1's return (E1's 120 min of incubation end
/// after 400).
///
/// **Before 5b:** sjf admitted E2 before it had arrived and back-dated E1, over capacity.
#[test]
fn wc_the_shortest_job_is_not_admitted_before_it_arrives() {
    let experiments = vec![chain(0.0, &[("Single/Long", 300.0)]), chain(10.0, &[("Single/Long", 40.0); 3]), chain(400.0, &[("Single/Long", 10.0)])];
    let r = gated("sjf", 1, experiments);
    assert_causal(&r);
    assert_eq!(peak_slots(&r), 1, "one slot, one plate in it at a time");
    let (e0, e1, e2) = (stay(&r, 0), stay(&r, 1), stay(&r, 2));
    assert!(e0.1 < 400.0 && e1.0 + 120.0 > 400.0, "precondition: E1 enters before E2 exists and is still in at 400");
    assert_eq!(e1.0, e0.1, "E1 enters the instant E0 returns");
    assert_eq!(e2.0, e1.1, "E2 enters the instant E1 returns");
}
