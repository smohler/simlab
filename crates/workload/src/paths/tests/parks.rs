//! A Q3 park is overhead, not work (rebuild slice 12, user ruling): its minutes are not
//! processing in `execution_efficiency`.

use super::super::{compute_dot_overhead, DotPath};

/// Two 10-minute visits back to back, nothing waiting: with both real work the dot is 0%
/// overhead; when the second is a park, half of its 20 active minutes are overhead.
#[test]
fn a_parks_minutes_count_as_overhead_not_processing() {
    let mut dot = DotPath::new(0, 0, 0);
    dot.arrivals = vec![0.0, 10.0];
    dot.departures = vec![10.0, 20.0];
    dot.idles = vec![0.0, 0.0];
    dot.parks = vec![false, false];
    assert_eq!(compute_dot_overhead(&dot, 0.0), 0.0);
    dot.parks = vec![false, true];
    assert_eq!(compute_dot_overhead(&dot, 0.0), 50.0);
}
