//! `summarize`: the analysis worker's one-run entry. It must answer the very figures the full
//! `simulate` / `simulate_lab` run reports, and refuse with a message rather than a panic.
use crate::*;

const PARAMS: &str = r#"{"total_experiments": 60, "bpa_num": 3, "ipb_num": 5, "class_mix": [1, 1, 0]}"#;

const LAB: &str = r#"{
  "lab": { "name": "Page" },
  "transit": {},
  "bench": [
    { "name": "A", "instruments": [
      { "name": "Hotel", "capacity": "single", "duration": "short", "processing_time": 2 },
      { "name": "Handler", "capacity": "multi", "duration": "short", "processing_time": 9 } ] },
    { "name": "B", "instruments": [
      { "name": "Reader", "capacity": "single", "duration": "long", "processing_time": 6 },
      { "name": "Bin", "capacity": "trash" } ] }
  ]
}"#;

fn json(s: &str) -> serde_json::Value {
    serde_json::from_str(s).expect("valid JSON out")
}

const FIGURES: [&str; 8] = [
    "total",
    "completed",
    "rerouted",
    "avg_time",
    "avg_idle_time",
    "execution_efficiency",
    "facility_utilization",
    "system_efficiency",
];

fn same_figures(summary: &serde_json::Value, results: &serde_json::Value) {
    for k in FIGURES {
        assert_eq!(summary[k], results[k], "{k}: {summary} vs {results}");
    }
}

#[test]
fn a_random_layout_summary_is_the_full_runs_figures() {
    let full = json(&simulate(PARAMS, 7));
    let summary = json(&summarize(PARAMS, "", "", 7));
    same_figures(&summary, &full["results"]);
    assert!(summary.get("experiments").is_none(), "only the figures cross: {summary}");
    assert_eq!(summary["class_use"], full["results"]["class_use"], "the per-class split crosses too");
    assert!(summary["class_use"][0]["busy_pct"].is_number(), "{summary}");
}

#[test]
fn a_declared_lab_summary_is_the_full_runs_figures() {
    let full = json(&simulate_lab(PARAMS, LAB, 3));
    let summary = json(&summarize(PARAMS, LAB, "", 3));
    same_figures(&summary, &full["results"]);
    assert_eq!(summary["total_instruments"], 4);
}

/// The Start view's answer draws each finished experiment's time to result and each type's busy
/// share from a summary: the run's own, carried across without the run's visits.
#[test]
fn a_summary_carries_each_experiments_time_to_result_and_each_types_busy_share() {
    let typed = LAB.replace(r#""name": "Handler","#, r#""name": "Handler", "type": "Liquid handler","#);
    let full = json(&simulate_lab(PARAMS, &typed, 3));
    let summary = json(&summarize(PARAMS, &typed, "", 3));
    let times: Vec<f64> = full["results"]["experiments"].as_array().unwrap().iter()
        .filter(|e| e["finish"].as_f64().is_some_and(|f| f >= e["requested"].as_f64().unwrap()))
        .map(|e| e["finish"].as_f64().unwrap() - e["requested"].as_f64().unwrap()).collect();
    assert!(!times.is_empty());
    assert_eq!(summary["result_times"], serde_json::json!(times));
    assert_eq!(summary["type_use"], full["results"]["type_use"], "{summary}");
    assert!(summary["type_use"].as_array().unwrap().iter().any(|u| u["type"] == "Liquid handler"));
}

/// What `Parameters::validate` refuses (here: one slot per bench for every type the ratios ask).
#[test]
fn an_impossible_layout_is_an_error_not_a_panic() {
    let out = json(&summarize(r#"{"ipb_num": 1}"#, "", "", 1));
    assert!(out["error"].is_string(), "{out}");
    let bad = json(&summarize(PARAMS, r#"{"bench": []}"#, "", 1));
    assert!(bad["error"].is_string(), "{bad}");
}

#[test]
fn malformed_params_are_an_error_not_a_panic() {
    let out = json(&summarize("not json", "", "", 1));
    assert!(out["error"].as_str().unwrap().starts_with("params"), "{out}");
}

const FILE: &str = r#"{"experiments": [
  {"submit_time": 0, "samples": 2, "steps": [{"kind": "liquid", "samples": [0, 1], "deps": []}]},
  {"submit_time": 5, "samples": 1, "steps": [{"kind": "incubate", "samples": [0], "deps": []}]}
]}"#;

/// An experiment file in force is the week: the summary runs it as `simulate_experiments` does.
#[test]
fn an_experiment_file_summary_is_the_files_runs_figures() {
    let full = json(&simulate_experiments(PARAMS, FILE, "", 5));
    let summary = json(&summarize(PARAMS, "", FILE, 5));
    same_figures(&summary, &full["results"]);
    assert_eq!(summary["total"], 2, "the file, not total_experiments, is the demand");
    let on_lab = json(&summarize(PARAMS, LAB, FILE, 5));
    same_figures(&on_lab, &json(&simulate_experiments(PARAMS, FILE, LAB, 5))["results"]);
}

#[test]
fn a_bad_experiment_file_is_an_error_not_a_panic() {
    let out = json(&summarize(PARAMS, "", r#"{"experiments": [{"steps": [{"deps": [3]}]}]}"#, 1));
    assert!(out["error"].is_string(), "{out}");
}
