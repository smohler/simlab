//! Execution efficiency's clock starts when the experiment's FIRST plate starts (user ruling,
//! 2026-11-29): every minute after that which is not service counts against it, waiting for a
//! turn at an instrument and waiting for siblings included. Only the wait before the experiment
//! has started at all is excused, which is what lets a rule that admits wisely score well.

use super::super::{compute_overhead_pct, DotPath};

/// A plate whose visits are `(arrival, idle, departure)`.
fn dot(dot_id: usize, visits: &[(f64, f64, f64)]) -> DotPath {
    let mut d = DotPath::new(0, dot_id, 0);
    d.arrivals = visits.iter().map(|v| v.0).collect();
    d.idles = visits.iter().map(|v| v.1).collect();
    d.departures = visits.iter().map(|v| v.2).collect();
    d.idle_time = d.idles.iter().sum();
    d.parks = vec![false; visits.len()];
    d
}

/// Served 0-10, arrives at the next instrument at 11, waits 100 min for its turn, served 111-121.
/// Active = 121 min, work = 20, so 101/121 = 83.5% overhead. The old metric deducted the 100-min
/// wait from both terms and read 1/21 = 4.8%.
#[test]
fn waiting_for_a_turn_after_the_start_is_overhead() {
    let d = dot(0, &[(0.0, 0.0, 10.0), (11.0, 100.0, 121.0)]);
    let pct = compute_overhead_pct(&[d]);
    assert!((pct - 101.0 / 121.0 * 100.0).abs() < 1e-9, "got {pct}");
}

/// Arrives at 0 but waits 50 min before its first service: the experiment has not started, so
/// that wait is excused. Served 50-60 and 61-71: 1 min of transit in 21 active = 4.8%.
#[test]
fn waiting_before_the_first_start_is_excused() {
    let d = dot(0, &[(0.0, 50.0, 60.0), (61.0, 0.0, 71.0)]);
    let pct = compute_overhead_pct(&[d]);
    assert!((pct - 1.0 / 21.0 * 100.0).abs() < 1e-9, "got {pct}");
}

/// Plate A is served 0-10, so the experiment starts at 0. Plate B waits 30 min to be served
/// 30-40: its clock started with A's, so it is 30/40 = 75% overhead and A is 0%; the experiment
/// averages 37.5%. The old metric excused B's wait and read 0%.
#[test]
fn a_sibling_waiting_after_the_first_plate_started_is_overhead() {
    let a = dot(0, &[(0.0, 0.0, 10.0)]);
    let b = dot(1, &[(0.0, 30.0, 40.0)]);
    let pct = compute_overhead_pct(&[a, b]);
    assert!((pct - 37.5).abs() < 1e-9, "got {pct}");
}
