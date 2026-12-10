//! Scenario naming for the 2D failure grid. Split out of `benchmark/twod.rs`
//! (C7): that file was 270 LOC against the 250 limit. Pure move, no behaviour
//! change.
//!
//! Maps a (fail_rate, downtime) pair to the grid cell name printed in the
//! analysis banner — "NORMAL (baseline)" through "APOCALYPSE" — and falls back
//! to "CUSTOM" for any pair off the 3×3 grid.

pub fn scenario_label(fail_rate: f64, downtime: f64) -> &'static str {
    if (fail_rate - 0.02).abs() < 0.001 {
        return label_for_low_fail_rate(downtime);
    }
    if (fail_rate - 0.10).abs() < 0.001 {
        return label_for_medium_fail_rate(downtime);
    }
    if (fail_rate - 0.50).abs() < 0.001 {
        return label_for_high_fail_rate(downtime);
    }
    "CUSTOM"
}

fn label_for_low_fail_rate(downtime: f64) -> &'static str {
    if (downtime - 30.0).abs() < 0.1 {
        "NORMAL (baseline)"
    } else if (downtime - 300.0).abs() < 0.1 {
        "LONG DOWNTIME"
    } else if (downtime - 3000.0).abs() < 0.1 {
        "EXTREME DOWNTIME"
    } else {
        "CUSTOM"
    }
}

fn label_for_medium_fail_rate(downtime: f64) -> &'static str {
    if (downtime - 30.0).abs() < 0.1 {
        "FREQUENT FAILURES, BRIEF"
    } else if (downtime - 300.0).abs() < 0.1 {
        "HIGH IMPACT"
    } else if (downtime - 3000.0).abs() < 0.1 {
        "CRITICAL CONDITIONS"
    } else {
        "CUSTOM"
    }
}

fn label_for_high_fail_rate(downtime: f64) -> &'static str {
    if (downtime - 30.0).abs() < 0.1 {
        "CHAOS (50% fail, quick recovery)"
    } else if (downtime - 300.0).abs() < 0.1 {
        "DISASTER"
    } else if (downtime - 3000.0).abs() < 0.1 {
        "APOCALYPSE"
    } else {
        "CUSTOM"
    }
}

#[cfg(test)]
mod tests;
