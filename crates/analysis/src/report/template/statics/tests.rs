use super::*;
use crate::benchmark::scenario_label;

const FAIL_RATES: [f64; 3] = [0.02, 0.10, 0.50];
const DOWNTIMES: [f64; 3] = [30.0, 300.0, 3000.0];

fn desc(name: &str) -> Option<&'static str> {
    SCENARIO_DESCS.iter().find(|(n, _)| *n == name).map(|(_, d)| *d)
}

#[test]
fn every_label_the_2d_analysis_can_emit_has_a_description() {
    for fail_rate in FAIL_RATES {
        for downtime in DOWNTIMES {
            let label = scenario_label(fail_rate, downtime);
            assert!(desc(label).is_some(), "no description for {label:?}");
        }
    }
}

#[test]
fn the_three_priority_distributions_have_descriptions_too() {
    for name in ["uniform", "burst", "bimodal"] {
        assert!(desc(name).is_some(), "no description for {name:?}");
    }
}

#[test]
fn no_scenario_name_is_listed_twice() {
    for (i, (a, _)) in SCENARIO_DESCS.iter().enumerate() {
        for (b, _) in &SCENARIO_DESCS[i + 1..] {
            assert_ne!(a, b, "{a:?} appears twice");
        }
    }
    assert_eq!(SCENARIO_DESCS.len(), 12, "9 failure scenarios + 3 priority");
}

#[test]
fn a_failure_description_states_both_the_rate_and_the_downtime() {
    for fail_rate in FAIL_RATES {
        for downtime in DOWNTIMES {
            let text = desc(scenario_label(fail_rate, downtime)).expect("described");
            let pct = format!("{}% fail rate", (fail_rate * 100.0).round() as i64);
            assert!(text.contains(&pct), "{text:?} lacks {pct:?}");
            assert!(text.contains(&format!("{downtime:.0} min downtime")), "{text:?}");
        }
    }
}

#[test]
fn a_priority_description_states_its_range_rather_than_a_fail_rate() {
    for name in ["uniform", "burst", "bimodal"] {
        let text = desc(name).expect("described");
        assert!(text.starts_with("**Distribution:** Priority ["), "{text:?}");
        assert!(!text.contains("fail rate"), "{text:?}");
    }
}

#[test]
fn an_unlisted_scenario_has_no_description_at_all() {
    for name in ["", "CUSTOM", "normal (baseline)", "APOCALYPSE "] {
        assert!(desc(name).is_none(), "{name:?} must not match");
    }
}

#[test]
fn the_failure_matrix_tabulates_all_nine_scenarios() {
    let rows = FAILURE_MATRIX.lines().filter(|l| l.starts_with("| 2%") || l.starts_with("| 10%") || l.starts_with("| 50%"));
    assert_eq!(rows.count(), 9, "one row per fail_rate x downtime cell");
    for downtime in ["30 min", "300 min", "3000 min"] {
        assert!(FAILURE_MATRIX.contains(downtime), "{downtime}");
    }
}

#[test]
fn the_priority_matrix_tabulates_the_three_distributions_with_their_ranges() {
    for (name, range) in [("uniform", "[0-9]"), ("burst", "[5-9]"), ("bimodal", "[0-4]")] {
        let row = format!("| {name} | {range} |");
        assert!(PRIORITY_MATRIX.contains(&row), "missing row {row:?}");
    }
}

#[test]
fn both_matrices_are_markdown_sections_that_end_in_a_newline() {
    for matrix in [FAILURE_MATRIX, PRIORITY_MATRIX] {
        assert!(matrix.starts_with("## "), "{:?}", &matrix[..20]);
        assert!(matrix.ends_with('\n'), "a table must not run into the next line");
    }
}
