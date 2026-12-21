//! The sizing entries answer rows of ordinary runs, and refuse with a message.
use crate::*;

const PARAMS: &str = r#"{"total_experiments": 60, "fail_rate": 0.0}"#;
const FILE: &str = r#"{"experiments":[{"name":"A","count":20,"samples":1,"steps":[{"kind":"Single/Long","type":"Incubator","samples":[0],"deps":[],"duration":300}],"measure_type":"Plate reader","measure_min":5}]}"#;

fn json(s: &str) -> serde_json::Value {
    serde_json::from_str(s).expect("valid JSON out")
}

/// The lab a row hands back, run as a lab, reads the row's own figures.
#[test]
fn a_rows_lab_run_on_its_own_reads_the_rows_figures() {
    let first = json(&lab_step(PARAMS, "", FILE, 7, "[]", 50, ""));
    let next = first["row"]["next"].to_string();
    let second = json(&lab_step(PARAMS, "", FILE, 7, &next, 50, ""));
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

/// Each count names the window its arrivals were drawn over, as the CLI does: "a week" only at
/// 10 080 minutes. A file of entries at fixed minutes is scaled, not refused, and says how.
#[test]
fn a_count_names_its_window_and_how_fixed_minutes_were_scaled() {
    let at = |params: &str, file: &str| json(&load_point(params, "", file, 7, 9))["row"].clone();
    assert_eq!((at(PARAMS, FILE)["window"].as_str(), at(PARAMS, FILE)["timed"].is_null()), (Some("a week"), true));
    let two = r#"{"total_experiments": 60, "fail_rate": 0.0, "sim_duration": 20160}"#;
    assert_eq!(at(two, FILE)["window"], "in 14.0 days");
    let timed = FILE.replace(r#""count":20,"#, r#""submit_time":30,"#);
    let row = at(PARAMS, &timed);
    assert_eq!(row["point"]["figures"]["experiments"], 4, "one entry at a fixed minute, four times over: {row}");
    assert!(row["timed"].as_str().is_some_and(|t| t.starts_with("1 entry at a fixed submit_time")), "{row}");
    assert!(row["point"]["busiest"]["name"].is_string() && row["point"]["short"].is_array(), "{row}");
}

/// A zone of the lab on hand, grown one copy at a time; only the zones its benches name are offered.
#[test]
fn a_zone_grows_by_its_copies() {
    let lab = json(&crate::lab_from_toml(CELL)).to_string();
    let cell = r#"{"samples":1,"zone":"cell","measure_kind":"Single/Short","steps":[{"kind":"Multi/Long","samples":[0],"deps":[]}]}"#;
    let file = format!(r#"{{"experiments":[{cell},{cell}]}}"#);
    let step = |copies| json(&zone_step(PARAMS, &lab, &file, 7, "cell", copies, 50));
    let one = step(1);
    assert_eq!((&one["row"]["rung"]["kinds"][0]["instruments"], &one["row"]["next"]), (&serde_json::json!(1), &serde_json::json!([2])), "{one}");
    assert_eq!(step(2)["row"]["rung"]["instruments"], 7, "3 instruments a copy, twice, and the bin");
    assert_eq!(json(&lab_zones(&lab)), serde_json::json!(["cell"]));
    assert!(json(&zone_step(PARAMS, &lab, &file, 7, "bay", 1, 50))["error"].as_str().unwrap().contains("no zone"));
    assert!(json(&lab_zones("not json"))["error"].is_string());
}

const CELL: &str = r#"
[[zone]]
name = "cell"
batches = 1
[[bench]]
name = "Cell"
zone = "cell"
instruments = [
  { name = "Hotel", capacity = "storage", processing_time = 1.0 },
  { name = "Handler", capacity = "multi", duration = "long", processing_time = 10.0 },
  { name = "Reader", capacity = "single", duration = "short", processing_time = 30.0 },
]
[[bench]]
name = "Bay"
instruments = [{ name = "Bin", capacity = "trash" }]
"#;

#[test]
fn a_refusal_is_a_message() {
    assert!(json(&lab_step(PARAMS, "", FILE, 7, "[]", 2, ""))["error"].as_str().unwrap().contains("most allowed is 2"));
    assert!(json(&lab_step(PARAMS, "", FILE, 7, "[1]", 50, ""))["error"].is_string());
    assert!(json(&load_point(PARAMS, "", FILE, 7, 10))["error"].is_string());
    assert!(json(&load_point("not json", "", "", 7, 0))["error"].is_string());
}

/// Asked to stop on time, the list ends at the first lab that meets every due time the work states,
/// as `--until on-time` does; work that states none is refused with why.
#[test]
fn a_list_asked_to_stop_on_time_ends_at_the_first_lab_on_time() {
    let due = FILE.replace(r#""count":20,"#, r#""count":20,"due_in":100000,"#);
    let first = json(&lab_step(PARAMS, "", &due, 7, "[]", 50, "on-time"));
    assert_eq!((first["row"]["ended"].as_str(), first["row"]["next"].is_null()), (Some("on_time"), true), "{first}");
    assert!(json(&lab_step(PARAMS, "", FILE, 7, "[]", 50, "on-time"))["error"].as_str().unwrap().contains("due"));
    assert_eq!(json(&lab_step(PARAMS, "", &due, 7, "[]", 50, ""))["row"]["ended"], serde_json::Value::Null);
}
