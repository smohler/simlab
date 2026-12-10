use super::*;
use crate::benchmark::constants::{DOWNTIMES, FAIL_RATES};

/// Every cell of the 3×3 grid the analysis actually iterates must be named.
/// `benchmark/tests.rs::scenario_label_all_cases` pins the nine literals; this
/// pins that they come from `FAIL_RATES`/`DOWNTIMES` rather than hardcoded pairs.
#[test]
fn every_cell_of_the_iterated_grid_has_a_name() {
    assert_eq!(FAIL_RATES.len() * DOWNTIMES.len(), 9);
    for &fail_rate in FAIL_RATES {
        for &downtime in DOWNTIMES {
            let label = scenario_label(fail_rate, downtime);
            assert_ne!(label, "CUSTOM", "grid cell {fail_rate}/{downtime} unnamed");
        }
    }
}

/// Nine cells, nine distinct names — the banner would be ambiguous otherwise.
#[test]
fn the_nine_grid_names_are_all_distinct() {
    let mut seen = Vec::new();
    for &fail_rate in FAIL_RATES {
        for &downtime in DOWNTIMES {
            let label = scenario_label(fail_rate, downtime);
            assert!(!seen.contains(&label), "{label} used twice");
            seen.push(label);
        }
    }
}

/// A known fail_rate with an unknown downtime falls back per-row. The existing
/// suite only covers (0.99, 9999.0), where BOTH coordinates are off-grid.
#[test]
fn a_known_fail_rate_with_an_off_grid_downtime_is_custom() {
    for &fail_rate in FAIL_RATES {
        assert_eq!(scenario_label(fail_rate, 999.0), "CUSTOM");
        assert_eq!(scenario_label(fail_rate, 0.0), "CUSTOM");
    }
}

/// The fail_rate match is a 0.001 window, so a rate just inside it still names
/// its row and one just outside falls straight through to "CUSTOM".
#[test]
fn the_fail_rate_tolerance_window_is_half_open_at_one_thousandth() {
    assert_eq!(scenario_label(0.0205, 30.0), "NORMAL (baseline)");
    assert_eq!(scenario_label(0.0195, 30.0), "NORMAL (baseline)");
    assert_eq!(scenario_label(0.021, 30.0), "CUSTOM", "0.001 is NOT < 0.001");
}

/// The 0.1-minute downtime window, MEASURED rather than assumed. At 30 the
/// exclusive bound behaves as written (30.1 is out), but at 3000 the subtraction
/// `3000.1 - 3000.0` evaluates to 0.09999999999990905, so 3000.1 lands INSIDE.
/// Recorded as-is: C7 forbids changing behaviour, and no caller passes 3000.1.
#[test]
fn the_downtime_tolerance_window_widens_with_magnitude() {
    assert_eq!(scenario_label(0.50, 3000.05), "APOCALYPSE");
    assert_eq!(scenario_label(0.50, 2999.95), "APOCALYPSE");
    assert_eq!(scenario_label(0.50, 3000.1), "APOCALYPSE", "float slack at 3e3");
    assert_eq!(scenario_label(0.50, 3000.15), "CUSTOM");
    assert_eq!(scenario_label(0.02, 30.1), "CUSTOM", "exact at 3e1");
}

/// The returned name is `&'static str`, so the same pair always yields the same
/// pointer — callers store it in report structs without cloning.
#[test]
fn repeated_calls_return_the_same_static_string() {
    let a = scenario_label(0.10, 300.0);
    let b = scenario_label(0.10, 300.0);
    assert_eq!(a, "HIGH IMPACT");
    assert!(std::ptr::eq(a, b), "expected one interned &'static str");
}
