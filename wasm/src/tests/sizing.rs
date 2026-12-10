//! The sizing entries answer rows of ordinary runs, and refuse with a message.
use crate::*;

const PARAMS: &str = r#"{"total_experiments": 60, "fail_rate": 0.0}"#;
const FILE: &str = r#"{"experiments":[{"name":"A","count":20,"samples":1,"steps":[{"kind":"incubate","type":"Incubator","samples":[0],"deps":[],"duration":300}],"measure_type":"Plate reader","measure_min":5}]}"#;

fn json(s: &str) -> serde_json::Value {
    serde_json::from_str(s).expect("valid JSON out")
}

/// The lab a row hands back, run as a lab, reads the row's own figures.
#[test]
fn a_rows_lab_run_on_its_own_reads_the_rows_figures() {
    let first = json(&lab_step(PARAMS, "", FILE, 7, "[]", 50));
    let next = first["row"]["next"].to_string();
    let second = json(&lab_step(PARAMS, "", FILE, 7, &next, 50));
    let rung = &second["row"]["rung"];
    let run = json(&summarize(PARAMS, &rung["lab"].to_string(), FILE, 7));
    assert_eq!(rung["figures"]["utilization"], run["facility_utilization"]);
    assert_eq!(rung["figures"]["execution_efficiency"], run["execution_efficiency"]);
    assert_eq!(rung["figures"]["system_efficiency"], run["system_efficiency"]);
    assert_eq!((&rung["instruments"], second["goal"].as_str()), (&run["total_instruments"], Some("throughput")));
}

#[test]
fn a_count_is_the_same_lab_with_more_to_do() {
    let at = |i| json(&load_point(PARAMS, "", FILE, 7, i));
    assert_eq!((at(0)["row"]["point"]["figures"]["experiments"].as_u64(), at(9)["row"]["point"]["figures"]["experiments"].as_u64()), (Some(5), Some(80)));
    assert_eq!(at(0)["row"]["of"], 10);
}

#[test]
fn a_refusal_is_a_message() {
    assert!(json(&lab_step(PARAMS, "", FILE, 7, "[]", 2))["error"].as_str().unwrap().contains("most allowed is 2"));
    assert!(json(&lab_step(PARAMS, "", FILE, 7, "[1]", 50))["error"].is_string());
    assert!(json(&load_point(PARAMS, "", FILE, 7, 10))["error"].is_string());
    assert!(json(&load_point("not json", "", "", 7, 0))["error"].is_string());
}
