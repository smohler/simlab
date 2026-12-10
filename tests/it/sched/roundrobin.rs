//! roundrobin versus fcfs, pinned by hand-derived timetables (rebuild slice 6). The rule is a
//! circular FIFO per instrument with a quantum of one step: an experiment's entry joins the
//! tail at the later of its arrival at the queue and the end of the instrument's last step for
//! that experiment. Lab: one Store (1 min), one Liquid handler, ONE incubator `Inc` (5 min),
//! zero transit; a retrieval costs 3 min and plates leave the Store one at a time.

use crate::harness::{chain, file, run, Run};
use serde_json::json;

pub(super) const LAB: &str = r#"
[lab]
name = "rr"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "A"
instruments = [
  { name = "Store",  capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Liquid", capacity = "multi",  duration = "short", processing_time = 1.0 },
  { name = "Inc",    capacity = "single", duration = "long",  processing_time = 5.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// `(experiment, start)` of every 60-minute step at Inc, in start order.
fn sixties(r: &Run) -> Vec<(usize, f64)> {
    let mut v: Vec<_> = r.at("Inc").into_iter().filter(|w| (w.end - w.start - 60.0).abs() < 1e-6).map(|w| (w.experiment_id, w.start)).collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    v
}

/// **Scenario:** E0 at 0 with two incubate-60 steps, E1 at 0 with one, E2 at 70 with one (one
/// plate each).
///
/// **By hand:** E0 reaches Inc at 3 and runs 3-63. It parks and rejoins the tail at about 64
/// (after its step ended at 63). E1 (ready 6) runs 63-123. At 123 E0 (tail time >= 64) and E2
/// (ready about 73) wait; E0 joined first, so E0 runs 123-183, then E2 183-243. fcfs serves the
/// same order, because with one plate per experiment no entry is held back: [0, 1, 0, 2].
#[test]
fn with_one_plate_per_experiment_roundrobin_is_fcfs() {
    let exps = || file(vec![chain(0.0, &[("incubate", 60.0); 2]), chain(0.0, &[("incubate", 60.0)]), chain(70.0, &[("incubate", 60.0)])]);
    for rule in ["roundrobin", "fcfs"] {
        let r = run(rule, LAB, &exps());
        let got = sixties(&r);
        let ids: Vec<usize> = got.iter().map(|g| g.0).collect();
        assert_eq!(ids, [0, 1, 0, 2], "{rule}");
        assert_eq!(got.iter().map(|g| g.1).collect::<Vec<_>>()[..2], [3.0, 63.0], "{rule}");
        assert_eq!(got[2].1, 123.0, "{rule}: E0's second step starts when E1's ends");
    }
}

/// **Scenario:** A (experiment 0, at 0) has two plates, each one incubate-60 (they converge at
/// the Liquid handler); B (experiment 1, at 0) has one plate and one incubate-60.
///
/// **By hand:** at the Store all three retrievals are ready at 0. A0 goes first (lowest entry
/// id), 0-3. At 3, A1's tail time is 3 (the Store just served A) and B's is 0, so B goes
/// 3-6 and A1 6-9. B reaches Inc at 6; A's plates converge and reach Inc at 9. fcfs
/// serves A0 at 0-3, A1 at 3-6, B at 6-9 and Inc as A, A, B: A0 6-66, A1 66-126, B 126-186.
/// Round-robin: B runs 6-66. At 66 A0 and A1 wait (tail time 9): A0 66-126. B's measurement
/// rejoined at 67 (tail time 67), A1's tail time is now 126 (A just had its turn): at 126 the
/// measurement (5 min) goes first, then A1 131-191. So the 60-minute order is B, A, A with
/// the second A step after B's other work: one step per experiment per turn.
#[test]
fn a_multi_plate_experiment_takes_one_step_per_turn() {
    let two = json!({ "samples": 2, "submit_time": 0.0, "steps": [{ "kind": "incubate", "samples": [0, 1], "deps": [], "duration": 60.0 }] });
    let exps = || file(vec![two.clone(), chain(0.0, &[("incubate", 60.0)])]);
    let rr = sixties(&run("roundrobin", LAB, &exps()));
    assert_eq!(rr, [(1, 6.0), (0, 66.0), (0, 131.0)], "roundrobin");
    let fcfs = sixties(&run("fcfs", LAB, &exps()));
    assert_eq!(fcfs, [(0, 6.0), (0, 66.0), (1, 126.0)], "fcfs");
}
