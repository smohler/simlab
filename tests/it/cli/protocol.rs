//! Submitted experiment graphs, end to end: a file goes in, the lab's real
//! instruments schedule it, the timetable comes out.
//!
//! The load-bearing assertion here is `dep_parallel_branches_overlap_in_time`.
//! It is UNSATISFIABLE under the round executor this feature replaced: that walk
//! put a full barrier (`round_clock`, the max over every dot's last departure)
//! between consecutive stages, so a declared parallel branch ran sequentially
//! whatever `deps` said. Everything else here guards a boundary — validation,
//! a declared duration, an unknown scheduler name.
//!
//! **File-run numbers, before and after rebuild slice 4** (measured with the CLI, not pinned:
//! `simlab --experiments <file> -s 42`, default parameters, default rule fcfs). The files are
//! this module's `FORK` and `CHAIN` experiments repeated 200 times with `submit_time` 50·i.
//! Slice 4 makes a file with no `measure` field measure EVERY declared plate (the user's default;
//! 51b936b's walk still drew a random subset). The middle column is 51b936b given the same file
//! with every plate listed in `measure`, which isolates that default from the slice's other
//! changes (measurement routed through the rule, the declared walk reading the live calendar).
//!
//! | file  | figure        | 51b936b | 51b936b, all measured | slice 4 |
//! |-------|---------------|---------|-----------------------|---------|
//! | FORK  | visits        | 4400    | 4800                  | 4800    |
//! | FORK  | avg_time min  | 1692.3  | 2728.2                | 4236.3  |
//! | FORK  | utilization % | 17.4    | 15.9                  | 13.2    |
//! | CHAIN | visits        | 2240    | 2400                  | 2400    |
//! | CHAIN | avg_time min  | 142.3   | 147.8                 | 143.7   |
//! | CHAIN | utilization % | 2.8     | 3.3                   | 3.3     |
//!
//! FORK overloads the default facility's Single/Long pool (two 240-minute incubations every
//! 50 minutes, and measurement draws on the same pool), so measuring twice as many plates
//! lengthens the queue there; CHAIN is uncontended and moves only by the extra visits.

use std::process::Command;

/// Four samples: one shared Multi/Short stage, then two two-sample incubate branches
/// that BOTH depend on it, then a rejoin. `duration` is declared so overlap is a
/// consequence of precedence rather than of two draws happening to agree.
const FORK: &str = r#"{ "experiments": [
  { "submit_time": 0.0, "samples": 4,
    "steps": [
      { "kind": "Multi/Short",   "samples": [0,1,2,3], "deps": [] },
      { "kind": "Single/Long", "samples": [0,1],     "deps": [0], "duration": 240.0 },
      { "kind": "Single/Long", "samples": [2,3],     "deps": [0], "duration": 240.0 },
      { "kind": "Multi/Short",   "samples": [0,1,2,3], "deps": [1,2] }
    ] } ] }"#;

/// Three stages in series over two samples, each waiting on the one before.
const CHAIN: &str = r#"{ "experiments": [
  { "samples": 2,
    "steps": [
      { "kind": "Multi/Short",   "samples": [0,1], "deps": [],  "duration": 20.0 },
      { "kind": "Single/Long", "samples": [0,1], "deps": [0], "duration": 20.0 },
      { "kind": "Multi/Short",   "samples": [0,1], "deps": [1], "duration": 20.0 }
    ] } ] }"#;

fn params() -> simlab::parameters::Parameters {
    simlab::parameters::Parameters { fail_rate: 0.0, ..Default::default() }
}

/// Run a submitted set through the real engine and hand back the timetable.
fn schedule(text: &str, name: &str) -> Vec<simlab::report::schedule::Row> {
    let p = params();
    let events = simlab::protocol::from_json(text, &p, 42).expect("valid submission");
    let g = simlab::graph::Graph::build(&p);
    let s = simlab::scheduler::try_from_name(name).expect("known scheduler");
    let r = simlab::engine::run(&g, &p, &events, 42, &*s);
    simlab::report::schedule::rows(&r, &g)
}

/// The occupancy of a step, identified by the pair of samples that meet there:
/// every row for those dots on one node, at one start stamp.
fn window(rows: &[simlab::report::schedule::Row], dot: usize, visit: usize) -> (f64, f64) {
    let mut mine: Vec<_> = rows.iter().filter(|r| r.dot_id == dot).collect();
    mine.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap());
    let r = mine.get(visit).unwrap_or_else(|| panic!("dot {dot} has no visit {visit}"));
    (r.start, r.end)
}

/// THE assertion. Two stages sharing a dependency must occupy their instruments
/// at the same time. Under a barrier executor the second branch could only start
/// after the first finished, so this fails by construction if `deps` stops being
/// real precedence.
#[test]
fn dep_parallel_branches_overlap_in_time() {
    for name in ["random", "fcfs", "edf", "benchaware"] {
        let rows = schedule(FORK, name);
        // Visit 0 is the storage retrieve, visit 1 the shared Multi/Short stage,
        // visit 2 the branch — dots 0/1 on one, dots 2/3 on the other.
        let left = window(&rows, 0, 2);
        let right = window(&rows, 2, 2);
        assert!(
            left.0 < right.1 && right.0 < left.1,
            "{name}: declared branches ran sequentially: {left:?} then {right:?}"
        );
        let nodes: Vec<usize> = [0usize, 2].iter().map(|&d| branch_node(&rows, d)).collect();
        assert_ne!(nodes[0], nodes[1], "{name}: both branches took the same instrument");
    }
}

fn branch_node(rows: &[simlab::report::schedule::Row], dot: usize) -> usize {
    let mut mine: Vec<_> = rows.iter().filter(|r| r.dot_id == dot).collect();
    mine.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap());
    mine[2].node
}

/// A protocol saying "incubate 240 minutes" must mean 240 minutes.
#[test]
fn a_declared_duration_is_honored_to_the_minute() {
    let rows = schedule(FORK, "random");
    for dot in 0..4 {
        let (s, e) = window(&rows, dot, 2);
        assert!((e - s - 240.0).abs() < 1e-9, "dot {dot} incubated {:.4} min, not the declared 240", e - s);
    }
    let chain = schedule(CHAIN, "random");
    for visit in 1..=3 {
        let (s, e) = window(&chain, 0, visit);
        assert!((e - s - 20.0).abs() < 1e-9, "chain stage {visit} ran {:.4} min, not the declared 20", e - s);
    }
}

/// An omitted duration defers to the instrument's own distribution rather than
/// collapsing to zero — otherwise a protocol that names only structure would
/// schedule instantaneous work.
#[test]
fn an_omitted_duration_falls_back_to_the_instrument() {
    let text = r#"{"experiments":[{"samples":2,"steps":[
        {"kind":"Multi/Short","samples":[0,1],"deps":[]}]}]}"#;
    let rows = schedule(text, "random");
    let (s, e) = window(&rows, 0, 1);
    assert!(e - s > 0.0, "an omitted duration scheduled zero work");
}

/// The submitted set REPLACES generated demand: N graphs in, N experiments out,
/// whatever `total_experiments` says.
#[test]
fn the_file_is_the_demand_and_total_experiments_is_ignored() {
    let one = r#"{"samples":2,"steps":[{"kind":"Multi/Short","samples":[0,1],"deps":[]}]}"#;
    let text = format!(r#"{{"experiments":[{}]}}"#, [one; 7].join(","));
    let p = simlab::parameters::Parameters { total_experiments: 900, ..params() };
    let events = simlab::protocol::from_json(&text, &p, 42).expect("valid submission");
    assert_eq!(events.len(), 7, "the file's count must win over total_experiments");
    let g = simlab::graph::Graph::build(&p);
    let r = simlab::engine::run(&g, &p, &events, 42, &simlab::scheduler::Random);
    assert_eq!(r.experiments.len(), 7);
    assert!(events.iter().all(|e| e.dag.is_some()), "a submitted event lost its graph");
}

fn rejected(text: &str) -> String {
    simlab::protocol::from_json(text, &params(), 42).expect_err("should have been rejected").to_string()
}

/// A file is a trust boundary. Each of these would otherwise reach the executor,
/// whose `deps` walk assumes backwards-pointing edges.
#[test]
fn a_malformed_protocol_is_rejected_by_name() {
    let cases: [(&str, &str); 4] = [
        (r#"{"experiments":[{"samples":1,"steps":[{"kind":"Multi/Short","samples":[0],"deps":[1]},
            {"kind":"Multi/Short","samples":[0],"deps":[]}]}]}"#, "not earlier"),
        (r#"{"experiments":[{"samples":2,"steps":[{"kind":"Multi/Short","samples":[0,9],"deps":[]}]}]}"#, "outside 0..2"),
        (r#"{"experiments":[{"samples":1,"steps":[{"kind":"centrifuge","samples":[0],"deps":[]}]}]}"#, "unknown kind"),
        (r#"{"experiments":[{"samples":0,"steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]}]}"#, "at least 1"),
    ];
    for (text, want) in cases {
        let e = rejected(text);
        assert!(e.contains(want), "expected {want:?} in: {e}");
    }
}

fn cli(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_simlab"))
        .args(args)
        .output()
        .expect("failed to run the CLI")
}

/// `from_name` falls back to fcfs for ANY unrecognized name, so a typo'd
/// `--scheduler` would silently run the wrong algorithm under the label the user
/// asked for. It must exit non-zero and say what the valid names are.
#[test]
fn an_unknown_scheduler_exits_non_zero_and_names_the_valid_set() {
    let out = cli(&["--simple", "--scheduler", "nosuchthing"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "a typo'd scheduler name exited 0");
    assert!(err.contains("unknown scheduler 'nosuchthing'"), "{err}");
    assert!(err.contains("benchaware") && err.contains("edf"), "the error must list the valid names: {err}");
}

/// A missing file is reported, not defaulted back onto generated demand.
#[test]
fn a_missing_experiments_file_exits_non_zero() {
    let out = cli(&["--experiments", "/tmp/simlab-no-such-protocols.json"]);
    assert!(!out.status.success(), "a missing experiments file exited 0");
    assert!(String::from_utf8_lossy(&out.stderr).contains("No such file"));
}
