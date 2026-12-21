//! The workcell example (`labs/workcells.toml`, `labs/workcells.json`) at the command line: it
//! runs, a rule comparison ranks on time to result, and the table says what a rule can decide in
//! a one-batch cell.

use super::sizing::ok;

const LAB: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/labs/workcells.toml");
const WEEK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/labs/workcells.json");

/// The example's 150 batches on three one-batch cells, each run to the end.
#[test]
fn the_workcell_example_runs() {
    let out = ok(&["--lab", LAB, "--experiments", WEEK]);
    assert!(out.contains("Lab: Three identical workcells"), "{out}");
    assert!(out.contains("Completed:       150"), "{out}");
}

/// A generated week on the example measures at its plate reader (`[lab] measure`), so a step mix
/// of the classes it holds runs (#138); before, it was refused for want of a Single/Long to measure
/// at. The default mix weights Single/Long and Multi/Short, which the cells hold none of, and the
/// refusal names the class and both remedies.
#[test]
fn a_generated_week_runs_on_the_classes_the_cells_hold() {
    let out = ok(&["--lab", LAB, "--class-mix", "0,0,1"]);
    assert!(out.contains("; measures on Plate reader") && out.contains("Completed:"), "{out}");
    let why = super::sizing::refused(&["--lab", LAB]);
    assert!(why.contains("the lab has no Single/Long instrument") && why.contains("set that weight to 0"), "{why}");
}

/// The time a comparison ranks on includes the wait at the gate: on one cell (copies = 1) every
/// batch queues for it, so time to result is far above time from admission, and the comparison's
/// first column is that figure. Its rows are sorted by it, and the cells note is under the table.
#[test]
fn a_comparison_ranks_on_time_to_result_and_says_what_a_cell_leaves_a_rule() {
    let one = super::sizing::scratch("one-cell.toml", &std::fs::read_to_string(LAB).unwrap().replace("copies = 3", "copies = 1"));
    let json: serde_json::Value = serde_json::from_str(&ok(&["--lab", &one, "--experiments", WEEK, "--compare", "schedulers", "fcfs,sjf", "--output", "json"])).unwrap();
    for row in json.as_array().unwrap() {
        let (result, admitted) = (row["avg_result_time"].as_f64().unwrap(), row["avg_time"].as_f64().unwrap());
        assert!(result > 5.0 * admitted, "the gate's wait is in time to result: {row}");
    }
    let table = ok(&["--lab", &one, "--experiments", WEEK, "--compare", "schedulers", "fcfs,sjf"]);
    assert!(table.contains("Scheduler | To result | Avg Time"), "{table}");
    let to_result = |l: &str| l.split('|').nth(1).and_then(|c| c.trim().trim_end_matches("min").trim().parse::<f64>().ok());
    let ranked: Vec<f64> = table.lines().filter_map(to_result).collect();
    assert!(ranked.len() == 2 && ranked[0] <= ranked[1], "sorted by time to result: {table}");
    assert!(table.contains("One-batch cells (cell)") && table.contains("fcfs's times"), "{table}");
}
