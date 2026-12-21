//! The round-robin discipline INSIDE multilevel's class 0 and inside every mlfq level (rebuild
//! slice 12, closing the slice-9 deferred item): if either were plain FIFO, no other test would
//! notice. Both reuse `roundrobin.rs`'s scenario and lab: A (experiment 0) has two plates, each
//! one incubate step, B (experiment 1) one plate and one incubate step, all at t=0; the steps are
//! 10 minutes, so no mlfq allotment (30 minutes at level 0) is used up and nothing is demoted.
//!
//! **By hand** (the Store's retrievals are A0 0-3, B 3-6, A1 6-9; `Inc`, the one incubator, is
//! also the measuring instrument, 5 min): B reaches `Inc` at 6 and runs 6-16. A0 and A1 wait
//! there (tail time 9); A0 runs 16-26. B's measurement rejoins at 17, but A1's tail time is now
//! 26 (A had its turn), so the measurement (26-31) goes before A1, which runs 31-41: the ten-
//! minute order is B, A, A, with the second A step after B's other work. A FIFO queue serves A, A,
//! B (A0 6-16, A1 16-26, B 26-36).

use super::roundrobin::LAB;
use crate::harness::{chain, file, run_with, Run};
use serde_json::json;

/// `(experiment, start)` of every 10-minute step at Inc, in start order.
fn tens(r: &Run) -> Vec<(usize, f64)> {
    let mut v: Vec<_> = r.at("Inc").into_iter().filter(|w| (w.end - w.start - 10.0).abs() < 1e-6).map(|w| (w.experiment_id, w.start)).collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    v
}

fn week() -> String {
    let two = json!({ "samples": 2, "submit_time": 0.0, "steps": [{ "kind": "Single/Long", "samples": [0, 1], "deps": [], "duration": 10.0 }] });
    file(vec![two, chain(0.0, &[("Single/Long", 10.0)])])
}

/// Class 0 takes one step per turn: B goes between A's two plates.
#[test]
fn multilevels_top_class_rotates_one_step_per_turn() {
    let r = run_with("multilevel", LAB, &week(), 42, |_, ev| ev.iter_mut().for_each(|e| e.class = Some(0)));
    assert_eq!(tens(&r), [(1, 6.0), (0, 16.0), (0, 31.0)]);
}

/// Every mlfq level rotates the same way.
#[test]
fn mlfqs_levels_rotate_one_step_per_turn() {
    let r = run_with("mlfq", LAB, &week(), 42, |_, _| {});
    assert_eq!(tens(&r), [(1, 6.0), (0, 16.0), (0, 31.0)]);
}
