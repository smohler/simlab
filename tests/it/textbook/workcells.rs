//! Rules on ONE-BATCH CELLS: a `[[zone]]` with `batches = 1` whose every copy holds one instrument
//! of each kind (`Graph::one_batch_cells`). A batch in such a cell has one candidate at every
//! routing and is alone in every queue, so a rule decides only which waiting batch enters the next
//! free cell (its admission pick) and which free copy it gets (its router, over copies that are
//! all empty and identical). This is the parallel-identical-machines problem: the admission rules
//! must order it as their algorithms say, and the rules that only route must run it at fcfs's
//! minutes (on a copy of their own choosing), which `docs/TESTING.md` allows only when shown by a
//! scenario, as here.
//!
//! **Scenario:** a store (hotel, bin) in no zone; the zone `cell`, 2 copies, 1 batch each, each
//! copy one liquid handler. Four one-plate batches arrive at 0, in file order: E0 long (100 min),
//! E1 short (10), E2 long (100), E3 short (10), each a single liquid step, nothing measured.

use crate::harness::{file, run, Run};

const LAB: &str = r#"
[[zone]]
name = "cell"
copies = 2
batches = 1

[[bench]]
name = "Store"
instruments = [
  { name = "Hotel", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Bin", capacity = "trash" },
]

[[bench]]
name = "Cell"
zone = "cell"
instruments = [{ name = "Handler", capacity = "multi", duration = "short", processing_time = 10.0 }]
"#;

/// One plate, one liquid step of `minutes`, kept in the cell, nothing measured.
fn batch(minutes: f64) -> serde_json::Value {
    serde_json::json!({ "samples": 1, "submit_time": 0.0, "zone": "cell", "measure": [],
        "steps": [{ "kind": "liquid", "samples": [0], "deps": [], "duration": minutes }] })
}

fn week() -> String {
    file(vec![batch(100.0), batch(10.0), batch(100.0), batch(10.0)])
}

/// When each experiment started its liquid step, on whichever copy's handler.
fn started(r: &Run, e: usize) -> f64 {
    r.of(e).iter().find(|v| v.instrument.as_deref().is_some_and(|n| n.starts_with("Handler"))).expect("a handler visit").start
}

/// The two batches that took the two free cells first.
fn first_two(r: &Run) -> [usize; 2] {
    let mut by: Vec<usize> = (0..4).collect();
    by.sort_by(|&a, &b| started(r, a).total_cmp(&started(r, b)).then(a.cmp(&b)));
    let mut two = [by[0], by[1]];
    two.sort_unstable();
    two
}

/// Precondition for every rule: one batch per copy, so no handler ever overlaps two.
fn one_at_a_time(r: &Run) {
    for h in ["Handler 1", "Handler 2"] {
        let v = r.at(h);
        assert!(v.windows(2).all(|w| w[0].end <= w[1].start), "{h} held two batches at once: {v:?}");
    }
}

/// **By hand:** all four wait at the gate at 0 and two cells are free. fcfs admits by submission,
/// ties in file order: E0 and E1. sjf admits the least work: E1 and E3 (10 min each), and the
/// longs only once a short has left (after 10). ljf the most: E0 and E2, and a short only after
/// a long has left (after 100).
#[test]
fn the_admission_rule_decides_which_batches_take_the_free_cells() {
    let fcfs = run("fcfs", LAB, &week());
    one_at_a_time(&fcfs);
    assert_eq!(first_two(&fcfs), [0, 1], "fcfs: first submitted first");
    let sjf = run("sjf", LAB, &week());
    one_at_a_time(&sjf);
    assert_eq!(first_two(&sjf), [1, 3], "sjf: the shortest batches take the cells");
    assert!(started(&sjf, 0).min(started(&sjf, 2)) >= started(&sjf, 1) + 10.0, "sjf: a long starts only after a short left");
    let ljf = run("ljf", LAB, &week());
    assert_eq!(first_two(&ljf), [0, 2], "ljf: the longest batches take the cells");
    assert!(started(&ljf, 1).min(started(&ljf, 3)) >= started(&ljf, 0) + 100.0, "ljf: a short starts only after a long left");
}

/// The rules that only route (they keep first-come-first-served admission and FIFO queues):
/// their one decision, the copy, is among empty identical copies, so every visit has fcfs's
/// minutes. WHICH copy may differ (random draws it: E0 on Handler 2 where fcfs puts it on
/// Handler 1), so the copy number is left out of the comparison and nothing else is.
const ROUTE_ONLY: [&str; 8] = ["random", "balanced", "shortestqueue", "mct", "benchaware", "adaptive", "lookahead", "momentum"];

/// Every visit: experiment, instrument with its copy number dropped ("Handler 2" is "Handler"),
/// and its exact start and end.
fn timetable(r: &Run) -> Vec<(usize, Option<String>, u64, u64)> {
    let kind = |n: &String| n.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end().to_string();
    let mut t: Vec<_> = r.rows.iter().map(|v| (v.experiment_id, v.instrument.as_ref().map(kind), v.start.to_bits(), v.end.to_bits())).collect();
    t.sort();
    t
}

#[test]
fn a_rule_that_only_routes_runs_a_one_batch_cell_at_fcfs_minutes() {
    let fcfs = run("fcfs", LAB, &week());
    assert_eq!(fcfs.graph.one_batch_cells(), ["cell"], "precondition: the zone is a one-batch cell");
    for rule in ROUTE_ONLY {
        assert_eq!(timetable(&run(rule, LAB, &week())), timetable(&fcfs), "{rule} differs from fcfs in a one-batch cell");
    }
}

/// Not a one-batch cell: two handlers on a copy (a routing decision inside the cell), or room
/// for two batches (a queue that can hold two). The collapse is then not claimed.
#[test]
fn a_cell_is_one_batch_only_with_one_of_each_kind_and_batches_1() {
    let two_handlers = LAB.replace("processing_time = 10.0 }]", "processing_time = 10.0 }, { name = \"Second\", capacity = \"multi\", duration = \"short\", processing_time = 10.0 }]");
    assert!(run("fcfs", &two_handlers, &week()).graph.one_batch_cells().is_empty());
    assert!(run("fcfs", &LAB.replace("batches = 1", "batches = 2"), &week()).graph.one_batch_cells().is_empty());
}
