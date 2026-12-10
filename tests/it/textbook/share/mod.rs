//! Fair-share rules (mlfq, cfs, stride, wfq, lottery) against their textbook definitions.
//!
//! Under the design (BRIEF Q1, Q3, preemption), the shared resource is INSTRUMENT TIME: each
//! instrument has a queue of waiting steps, a time slice is one step, and a running step is
//! never interrupted. So every share property here is measured in minutes of service at the
//! one contested instrument, `Inc`, read from the timetable, over a window in which every
//! experiment of the test still has work there ([`window`]).
//!
//! The lab has exactly one Single/Long instrument, so measurement (the same pool, chosen at
//! random today, P9) lands on `Inc` too: it is one more 10-minute slice of the same
//! experiment, and the arithmetic counts it as such. Shares are set as `tickets` on the
//! events (a file cannot declare them); each rule's weight is its tickets.

mod cfs;
mod lottery;
mod mlfq;
mod stride;
mod wfq;

use crate::harness::{Run, chain, file, run_with};
use simlab::report::schedule::Row;

/// One bench: a 1-minute plate hotel, a batch liquid handler, and ONE 10-minute incubator.
/// The bin is never visited; a lab without one is refused.
pub const LAB: &str = r#"
[lab]
name = "one incubator"
[transit]
within_bench = 0.5
between_benches = 0.5
[[bench]]
name = "Only"
instruments = [
  { name = "Hotel",  capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Liquid", capacity = "multi",  duration = "short", processing_time = 5.0 },
  { name = "Inc",    capacity = "single", duration = "long",  processing_time = 10.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// The contested instrument and its (constant) slice: one step = 10 minutes.
pub const INC: &str = "Inc";
pub const STEP: f64 = 10.0;

/// A one-plate experiment submitted at `submit` that incubates `steps` times in a row, each
/// step taking `Inc`'s own 10 minutes; with measurement it is `steps + 1` slices on `Inc`.
pub fn incubations(submit: f64, steps: usize) -> serde_json::Value {
    chain(submit, &vec![("incubate", 0.0); steps])
}

/// Run `rule` at `seed` on [`LAB`] with storage out of the picture (capacity 1000) and
/// experiment `i` holding `tickets[i]` shares.
pub fn run_shares(rule: &str, exps: Vec<serde_json::Value>, tickets: &[usize], seed: u64) -> Run {
    let tickets = tickets.to_vec();
    run_with(rule, LAB, &file(exps), seed, move |p, ev| {
        p.storage_capacity = 1000;
        for e in ev.iter_mut() {
            e.tickets = Some(tickets[e.experiment_id]);
        }
    })
}

/// The window in which every one of `ids` is backlogged at `Inc`: from the LAST of their first
/// arrivals there to the FIRST of their final departures from it.
pub fn window(r: &Run, ids: &[usize]) -> (f64, f64) {
    let mine = |id: usize| r.at(INC).into_iter().filter(move |v| v.experiment_id == id);
    let t0 = ids.iter().map(|&i| mine(i).map(|v| v.arrive).fold(f64::INFINITY, f64::min)).fold(f64::NEG_INFINITY, f64::max);
    let t1 = ids.iter().map(|&i| mine(i).map(|v| v.end).fold(f64::NEG_INFINITY, f64::max)).fold(f64::INFINITY, f64::min);
    (t0, t1)
}

/// Minutes of `row` inside `[t0, t1]`.
fn clipped(row: &Row, (t0, t1): (f64, f64)) -> f64 {
    (row.end.min(t1) - row.start.max(t0)).max(0.0)
}

/// Each of `ids`' `Inc` minutes inside `w`, as a running total after every visit in start
/// order: `prefixes[k][j]` is what `ids[j]` had received once the k-th visit had ended.
pub fn prefixes(r: &Run, ids: &[usize], w: (f64, f64)) -> Vec<Vec<f64>> {
    let mut total = vec![0.0; ids.len()];
    let mut out = Vec::new();
    for row in r.at(INC) {
        if let Some(j) = ids.iter().position(|&i| i == row.experiment_id) {
            total[j] += clipped(row, w);
        }
        out.push(total.clone());
    }
    out
}

/// Minutes `Inc` was in service inside `w`, whoever held it.
pub fn served(r: &Run, w: (f64, f64)) -> f64 {
    r.at(INC).into_iter().map(|row| clipped(row, w)).sum()
}

/// Precondition for a share test: the window is at least `slices` steps long and `Inc` never
/// idles in it, so the experiments really are dividing a saturated instrument.
pub fn assert_saturated(r: &Run, w: (f64, f64), slices: f64) {
    assert!(w.1 - w.0 >= slices * STEP, "window {w:?} is shorter than {slices} slices");
    let busy = served(r, w);
    assert!((busy - (w.1 - w.0)).abs() < 1e-6, "Inc idled inside {w:?}: busy {busy} min");
}

/// The 2:1 scenario shared by cfs, stride and wfq: experiments 0 and 1 hold 200 tickets,
/// 2 and 3 hold 100, all submitted at t=0, each with `steps` incubations (+ measurement).
pub fn two_to_one(rule: &str, steps: usize) -> Run {
    run_shares(rule, (0..4).map(|_| incubations(0.0, steps)).collect(), &[200, 200, 100, 100], 42)
}

/// The worst `|heavy - 2 x light|` minute balance over every prefix of the 2:1 window, and the
/// final (heavy, light) totals.
pub fn two_to_one_balance(r: &Run) -> (f64, f64, f64) {
    let w = window(r, &[0, 1, 2, 3]);
    let p = prefixes(r, &[0, 1, 2, 3], w);
    let worst = p.iter().map(|m| (m[0] + m[1] - 2.0 * (m[2] + m[3])).abs()).fold(0.0, f64::max);
    let last = p.last().expect("visits");
    (worst, last[0] + last[1], last[2] + last[3])
}

/// The newcomer scenario shared by cfs, stride and wfq: 0 and 1 (equal shares) start at t=0
/// with 30 incubations each; 2 (same share) arrives at t=200 with 20.
pub fn newcomer(rule: &str) -> Run {
    let exps = vec![incubations(0.0, 30), incubations(0.0, 30), incubations(200.0, 20)];
    run_shares(rule, exps, &[100, 100, 100], 42)
}

/// The worst pairwise gap in `Inc` minutes between 0, 1 and 2 over every prefix of the window
/// that opens when the newcomer reaches `Inc`.
pub fn newcomer_gap(r: &Run) -> f64 {
    let w = window(r, &[0, 1, 2]);
    let gap = |m: &Vec<f64>| (m[2] - m[0]).abs().max((m[2] - m[1]).abs()).max((m[0] - m[1]).abs());
    prefixes(r, &[0, 1, 2], w).iter().map(gap).fold(0.0, f64::max)
}
