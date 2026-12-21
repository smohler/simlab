//! `--size-lab` and `--load` at the command line: the lab a row stands for is a lab file that runs
//! as the row said, and what cannot be measured is refused by name.

use std::process::{Command, Output};

pub(super) const WEEK: &str = r#"{"experiments":[{"name":"A","count":40,"samples":1,"steps":[
  {"kind":"Multi/Long","type":"Liquid handler","samples":[0],"deps":[],"duration":15},
  {"kind":"Single/Long","type":"Incubator","samples":[0],"deps":[0],"duration":600}],"measure_type":"Imager","measure_min":10}]}"#;

pub(super) fn scratch(name: &str, text: &str) -> String {
    let path = std::env::temp_dir().join(format!("simlab-sizing-{}-{name}", std::process::id()));
    std::fs::write(&path, text).expect("temp file");
    path.to_string_lossy().into_owned()
}

pub(super) fn simlab(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_simlab")).args(args).output().expect("binary runs")
}

pub(super) fn ok(args: &[&str]) -> String {
    let out = simlab(args);
    assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

pub(super) fn refused(args: &[&str]) -> String {
    let out = simlab(args);
    assert!(!out.status.success(), "{args:?} ran");
    String::from_utf8(out.stderr).unwrap()
}

/// The seven-instrument row, its lab written as a file, and that file run: the same figures.
#[test]
fn a_picked_lab_runs_as_its_row_said() {
    let week = scratch("week.json", WEEK);
    let rows: serde_json::Value = serde_json::from_str(&ok(&["--size-lab", "--experiments", &week, "--output", "json"])).unwrap();
    let row = rows["labs"].as_array().unwrap().iter().find(|r| r["instruments"] == 7).expect("a lab of seven");
    let lab = scratch("lab.toml", &ok(&["--size-lab", "--pick", "7", "--experiments", &week]));
    let run = ok(&["--lab", &lab, "--experiments", &week]);
    let says = |label: &str, value: f64| assert!(run.contains(&format!("{label}{value:.1}")), "{label}{value:.1} in {run}");
    says("Facility util:   ", row["figures"]["utilization"].as_f64().unwrap());
    let avg = row["figures"]["avg_result_time"].as_f64().unwrap();
    assert!(run.lines().any(|l| l.trim_start().starts_with("A ") && l.contains(&format!("{avg:.1}"))), "{avg:.1} in {run}");
    assert_eq!(rows["goal"], "throughput");
}

#[test]
fn the_table_says_what_ended_it() {
    let week = scratch("ends.json", WEEK);
    assert!(ok(&["--size-lab", "--experiments", &week]).contains("no kind was ever all busy with a plate waiting"));
    assert!(ok(&["--size-lab", "--max-instruments", "6", "--experiments", &week]).contains("Ended at 6 instruments: the limit"));
    assert!(refused(&["--size-lab", "--max-instruments", "3", "--experiments", &week]).contains("need 5 instruments"));
}

/// Nothing is printed for a size the list never reaches, so no lab file is written of another.
#[test]
fn a_lab_the_list_never_reaches_is_not_written() {
    let week = scratch("pick.json", WEEK);
    let out = simlab(&["--size-lab", "--pick", "90", "--experiments", &week]);
    assert!(!out.status.success() && out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("there is no lab of 90"));
}

/// `--size-lab --kind cell` on a lab whose zone `cell` (hotel, handler, reader) takes one batch
/// at a time, with a bin in no zone, and four plates at 0: one row per number of copies. With 1,
/// 2 and 3 copies some plate waits at the gate for a copy, so it grows; with 4 every plate starts
/// at once and nothing waits, so it ends there. 3 instruments a copy plus the bin: 4, 7, 10, 13.
#[test]
fn sizing_a_zone_grows_its_copies_one_row_each() {
    let lab = scratch("cell.toml", r#"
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
"#);
    let one = r#"{"samples":1,"zone":"cell","measure_kind":"Single/Short","steps":[{"kind":"Multi/Long","samples":[0],"deps":[]}]}"#;
    let week = scratch("cells.json", &format!(r#"{{"experiments":[{}]}}"#, [one; 4].join(",")));
    let args = ["--size-lab", "--kind", "cell", "--lab", &lab, "--experiments", &week];
    let table = ok(&args);
    let rows: Vec<&str> = table.lines().skip(1).filter(|l| !l.starts_with("Ended")).collect();
    let sizes: Vec<&str> = rows.iter().map(|l| l.split_whitespace().next().unwrap()).collect();
    assert_eq!(sizes, ["4", "7", "10", "13"], "{table}");
    assert!(rows[1..].iter().all(|l| l.ends_with("cell")) && table.contains("Ended at 13 instruments"), "{table}");
    let json: serde_json::Value = serde_json::from_str(&ok(&[&args[..], &["--output", "json"]].concat())).unwrap();
    let copies: Vec<u64> = json["labs"].as_array().unwrap().iter().map(|r| r["kinds"][0]["instruments"].as_u64().unwrap()).collect();
    assert_eq!(copies, [1, 2, 3, 4]);
}

#[test]
fn load_scales_the_counts_on_the_lab_given() {
    let week = scratch("load.json", WEEK);
    let rows: serde_json::Value = serde_json::from_str(&ok(&["--load", "--experiments", &week, "--output", "json"])).unwrap();
    let counts: Vec<u64> = rows["loads"].as_array().unwrap().iter().map(|p| p["figures"]["experiments"].as_u64().unwrap()).collect();
    assert_eq!((counts[0], counts[3], counts[9]), (10, 40, 160));
    assert!(refused(&["--load", "--fidelity", "cloud"]).contains("--load"));
    assert!(refused(&["--load", "--size-lab"]).contains("cannot be used with"));
}

/// `--load --until on-time` on a week due within a day: every count it measured, and the most
/// it carried within that window, in a sentence; `--output json` gives the same search. Without a
/// window stated it is refused by name, and `--until` alone is refused.
#[test]
fn the_load_search_prints_its_rows_and_the_most_it_carried() {
    let week = scratch("due.json", &WEEK.replace(r#""count":40,"#, r#""count":40,"due_in":1440,"#));
    // Staffed round the clock, as written: a working day (the default) meets no 24 h window here.
    let always = scratch("always.json", r#"{"open_hour":0,"close_hour":24}"#);
    let table = ok(&["--load", "--until", "on-time", "--experiments", &week, "-p", &always]);
    assert!(table.contains("The most it carried within your windows:") || table.contains("still within your windows"), "{table}");
    let json: serde_json::Value = serde_json::from_str(&ok(&["--load", "--until", "on-time", "--experiments", &week, "-p", &always, "--output", "json"])).unwrap();
    assert!(json["capacity"]["points"].as_array().is_some_and(|p| !p.is_empty()));
    assert!(refused(&["--load", "--until", "on-time", "--experiments", &scratch("plain.json", WEEK)]).contains("says when it is due"));
    assert!(refused(&["--until", "on-time"]).contains("--until goes with --size-lab or --load"));
}
