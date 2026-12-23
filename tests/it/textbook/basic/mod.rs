//! Textbook tests for the basic and priority-band rules: random (today `greedy`), fcfs,
//! lcfs, balanced, roundrobin, shortestqueue, priority, multilevel.
//!
//! Every scenario runs a declared lab and a declared experiment file through the full
//! engine (`crate::harness`) and asserts on the timetable. The labs are one bench with
//! zero transit and constant times, so every expected number below is plain arithmetic.
//! Two engine facts every hand-worked number uses, both visible in today's timetables:
//! - A retrieval costs 3 min (2 min `STAGING_TIME` plus the Store's own 1 min), and the one
//!   Store retrieves one plate at a time, so plates submitted together reach the next
//!   instrument 3 min apart.
//! - Measurement is a visit to the Single/Long pool, the same pool as `incubate`, at that
//!   instrument's own `processing_time` (5 min here). Each lab whose contested step is
//!   Single/Long has exactly ONE Single/Long instrument when the choice of instrument must
//!   not matter, so today's random measurement pick (P9) decides nothing.
//!
//! The decisions every test assumes (2026-11-28): Q1 per-instrument queues, Q2 FIFO by
//! arrival at the instrument as every rule's tie-break, Q3 consecutive steps on one
//! instrument pass back through storage (no step here is time-sensitive), preemption only
//! between steps (a slice is one step). Assertions on order are written so that how long
//! the Q3 storage pass takes does not change them.

mod balanced;
mod fcfs;
mod lcfs;
mod multilevel;
mod priority;
mod random;
mod roundrobin;
mod shortestqueue;

use crate::harness::{chain, file, Run};
use simlab::report::schedule::Row;

const EPS: f64 = 1e-6;

/// One bench, zero transit, `(name, capacity, duration, processing_time)` per instrument,
/// and the trash every lab must have.
pub fn lab(instruments: &[(&str, &str, &str, f64)]) -> String {
    let rows: Vec<String> = instruments
        .iter()
        .map(|(n, c, d, t)| format!("  {{ name = \"{n}\", capacity = \"{c}\", {}processing_time = {t:?} }},", if d.is_empty() { String::new() } else { format!("duration = \"{d}\", ") }))
        .collect();
    let head = "[lab]\nname = \"basic\"\n[transit]\nwithin_bench = 0.0\nbetween_benches = 0.0\n";
    format!("{head}[[bench]]\nname = \"A\"\ninstruments = [\n{}\n  {{ name = \"Bin\", capacity = \"trash\" }},\n]\n", rows.join("\n"))
}

const STORE: (&str, &str, &str, f64) = ("Store", "storage", "", 1.0);
const CENTRIFUGE: (&str, &str, &str, f64) = ("Centrifuge", "multi", "short", 1.0);

/// One Store, one Centrifuge, ONE incubator `Inc` (also the only measurement instrument).
pub fn one() -> String {
    lab(&[STORE, CENTRIFUGE, ("Inc", "single", "long", 5.0)])
}

/// One Store, one Centrifuge, two identical incubators `Inc1`, `Inc2`.
pub fn two() -> String {
    lab(&[STORE, CENTRIFUGE, ("Inc1", "single", "long", 5.0), ("Inc2", "single", "long", 5.0)])
}

/// One Store and three identical incubators `Inc1`..`Inc3`.
pub fn three() -> String {
    lab(&[STORE, ("Inc1", "single", "long", 5.0), ("Inc2", "single", "long", 5.0), ("Inc3", "single", "long", 5.0)])
}

/// `experiment` with a declared priority.
pub fn with_priority(priority: u8, mut experiment: serde_json::Value) -> serde_json::Value {
    experiment["priority"] = priority.into();
    experiment
}

/// The gap probe (audit `gap2`, on [`two`]): E0 at 0 incubates 450; E1 at 0 spends 395 on
/// the Centrifuge before a 600-min incubation; E2 at 20 incubates 50.
pub fn gap_probe() -> String {
    file(vec![
        chain(0.0, &[("Single/Long", 450.0)]),
        chain(0.0, &[("Multi/Short", 395.0), ("Single/Long", 600.0)]),
        chain(20.0, &[("Single/Long", 50.0)]),
    ])
}

/// Visits to `name` that lasted exactly `minutes`, in start order.
pub fn lasting<'a>(r: &'a Run, name: &str, minutes: f64) -> Vec<&'a Row> {
    r.at(name).into_iter().filter(|v| (v.end - v.start - minutes).abs() < EPS).collect()
}

/// Experiment ids of [`lasting`], in start order.
pub fn order_lasting(r: &Run, name: &str, minutes: f64) -> Vec<usize> {
    lasting(r, name, minutes).iter().map(|v| v.experiment_id).collect()
}

/// Whether some plate is at `name` (arrived, not yet gone) at instant `t`.
pub fn holds(r: &Run, name: &str, t: f64) -> bool {
    r.rows.iter().any(|w| w.instrument.as_deref() == Some(name) && w.arrive <= t + EPS && t < w.end - EPS)
}

/// FIFO violations at `name`: `(a, b)` where `a` arrived first and `b` started first.
pub fn overtakes(r: &Run, name: &str) -> Vec<(usize, usize)> {
    let v = r.at(name);
    let mut out = Vec::new();
    for a in &v {
        for b in v.iter().filter(|b| a.arrive < b.arrive - EPS && b.start < a.start - EPS) {
            out.push((a.experiment_id, b.experiment_id));
        }
    }
    out
}

/// Priority inversions at `name`: `(started, waiting)` where `started` began while
/// `waiting`, of strictly higher priority, had already arrived and not yet started.
/// `priority[id]` is experiment `id`'s priority; every visit carries its experiment's.
pub fn inversions(r: &Run, name: &str, priority: &[u8]) -> Vec<(usize, usize)> {
    let v = r.at(name);
    let mut out = Vec::new();
    for s in &v {
        let waiting = |w: &&&Row| w.arrive < s.start - EPS && w.start > s.start + EPS;
        for w in v.iter().filter(waiting).filter(|w| priority[w.experiment_id] > priority[s.experiment_id]) {
            out.push((s.experiment_id, w.experiment_id));
        }
    }
    out
}

/// Visits lasting `minutes` that waited at one instrument of `pool` although another
/// instrument of the pool held no plate at the instant they arrived: `(experiment, where)`.
pub fn idle_bypasses(r: &Run, pool: &[&str], minutes: f64) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for name in pool {
        for v in lasting(r, name, minutes).into_iter().filter(|v| v.start > v.arrive + EPS) {
            if pool.iter().any(|other| other != name && !holds(r, other, v.arrive)) {
                out.push((v.experiment_id, (*name).to_string()));
            }
        }
    }
    out
}
