//! The carrier measures where people read results (issue #69): a lab with `[[carrier]]` prints late
//! deliveries, holding, blocking and each kind's busy share in the run's summary, a carrier table
//! under `--compare schedulers`, a `carriers` field in its JSON rows, and its figures under
//! `--seeds`; a lab without carriers prints none of it. `--sweep` and `--bench` refuse `--lab`, so
//! no carrier lab reaches them.

use std::path::PathBuf;
use std::process::Command;

/// `labs/small.toml` with an arm on each bench and one person for the whole lab.
fn carrier_lab(tag: &str) -> PathBuf {
    let arms = ["Prep", "Incubation", "Readout"].map(|b| format!("[[carrier]]\nname = \"Arm {b}\"\nkind = \"robot\"\ncount = 1\nbenches = [\"{b}\"]\n")).concat();
    let text = format!("{arms}[[carrier]]\nname = \"Tech\"\nkind = \"person\"\ncount = 1\n{}", std::fs::read_to_string("labs/small.toml").expect("the example lab"));
    let path = std::env::temp_dir().join(format!("simlab-carriers-{}-{tag}.toml", std::process::id()));
    std::fs::write(&path, text).expect("temp lab");
    path
}

fn stdout(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_simlab")).args(args).output().expect("simlab runs");
    assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn a_carrier_lab_prints_its_carrier_measures_and_a_lab_without_prints_none() {
    let lab = carrier_lab("run");
    let run = stdout(&["--lab", lab.to_str().unwrap(), "--seed", "3"]);
    for line in ["Carriers:        ", "  per experiment: ", "  Arm Prep (robot x1): ", "  Tech (person x1): "] {
        assert!(run.contains(line), "no {line:?} in\n{run}");
    }
    assert!(run.contains("late deliveries") && run.contains("min holding") && run.contains("min blocked") && run.contains("% of "));
    assert!(!stdout(&["--lab", "labs/small.toml", "--seed", "3"]).contains("Carriers"), "a lab without carriers prints nothing new");
}

#[test]
fn a_rule_comparison_on_a_carrier_lab_has_a_carrier_table_and_json_field() {
    let lab = carrier_lab("compare");
    let table = stdout(&["--lab", lab.to_str().unwrap(), "--compare", "schedulers", "fcfs,srtf"]);
    let at = table.find("Carriers, per experiment").expect("a carrier table");
    assert_eq!(table[at..].lines().filter(|l| l.starts_with("fcfs ") || l.starts_with("srtf ")).count(), 2, "one row per rule:\n{table}");
    let json = stdout(&["--lab", lab.to_str().unwrap(), "--compare", "schedulers", "fcfs,srtf", "--output", "json"]);
    let rows: Vec<serde_json::Value> = serde_json::from_str(&json).expect("json rows");
    assert!(rows.iter().all(|r| r["carriers"]["per_experiment"]["busiest_pct"].as_f64().is_some_and(|p| p > 0.0)), "{json}");
    let plain = stdout(&["--lab", "labs/small.toml", "--compare", "schedulers", "fcfs,srtf", "--output", "json"]);
    assert!(!plain.contains("carriers") && !stdout(&["--lab", "labs/small.toml", "--compare", "schedulers", "fcfs"]).contains("Carriers"));
}

#[test]
fn seeds_on_a_carrier_lab_spread_the_carrier_figures() {
    let lab = carrier_lab("seeds");
    let out = stdout(&["--lab", lab.to_str().unwrap(), "--seeds", "2"]);
    for name in ["Late deliveries per exp", "Late minutes per exp", "Holding minutes per exp", "Blocked minutes per exp", "Busiest carrier busy (%)"] {
        assert!(out.contains(name), "no {name} in\n{out}");
    }
    assert!(!stdout(&["--lab", "labs/small.toml", "--seeds", "2"]).contains("per exp"));
}

/// A lab whose instruments state a hotel prints the hotels' line under the carriers; a carrier lab
/// without one prints none.
#[test]
fn a_hotel_lab_prints_its_hotels_and_a_lab_without_prints_none() {
    let lab = carrier_lab("hotel");
    let text = std::fs::read_to_string(&lab).expect("temp lab").replace("processing_time = 30 }", "processing_time = 30, hotel = 2 }");
    assert!(text.contains("hotel = 2"), "the example lab has an instrument of 30 minutes");
    std::fs::write(&lab, text).expect("temp lab");
    let run = stdout(&["--lab", lab.to_str().unwrap(), "--seed", "3"]);
    assert!(run.contains("  hotels (") && run.contains("arm moves") && run.contains("swaps"), "no hotel line in\n{run}");
    assert!(!stdout(&["--lab", carrier_lab("nohotel").to_str().unwrap(), "--seed", "3"]).contains("hotels ("));
}
