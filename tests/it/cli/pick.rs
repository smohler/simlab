//! `--size-lab --pick` on a lab that states its operators and instrument hours: the printed lab
//! keeps them, so running it with `--lab` reads the row's figures. The writer used to drop both,
//! and the picked lab then ran round the clock with nobody needed to load it.

use super::sizing::{ok, scratch, WEEK};

/// The week's instruments, every one attended in office hours and loaded by one person.
const OFFICE: &str = r#"
[operators]
count = 1
hours = "08:00-18:00"

[[bench]]
name = "Bench"
instruments = [
  { name = "Hotel", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Handler", capacity = "multi", duration = "short", type = "Liquid handler", processing_time = 15.0, hours = "08:00-18:00", load = 5.0, unload = 5.0 },
  { name = "Incubator", capacity = "single", duration = "long", type = "Incubator", processing_time = 600.0, hours = "08:00-18:00" },
  { name = "Reader", capacity = "single", duration = "long", type = "Plate reader", processing_time = 10.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

#[test]
fn a_picked_lab_keeps_its_operators_and_hours_and_runs_as_its_row_said() {
    let (lab, week) = (scratch("office.toml", OFFICE), scratch("office.json", WEEK));
    let rows: serde_json::Value = serde_json::from_str(&ok(&["--size-lab", "--lab", &lab, "--experiments", &week, "--output", "json"])).unwrap();
    let row = &rows["labs"][1];
    let n = row["instruments"].as_u64().expect("a second row").to_string();
    let picked = ok(&["--size-lab", "--pick", &n, "--lab", &lab, "--experiments", &week]);
    assert!(picked.contains("[operators]\ncount = 1\nhours = \"08:00-18:00\""), "{picked}");
    assert!(picked.contains("hours = \"08:00-18:00\", load = 5.0, unload = 5.0"), "{picked}");
    let run = ok(&["--lab", &scratch("picked.toml", &picked), "--experiments", &week]);
    let util = row["figures"]["utilization"].as_f64().unwrap();
    assert!(run.contains(&format!("Facility util:   {util:.1}")), "{util:.1} in {run}");
    let avg = row["figures"]["avg_result_time"].as_f64().unwrap();
    assert!(run.lines().any(|l| l.trim_start().starts_with("A ") && l.contains(&format!("{avg:.1}"))), "{avg:.1} in {run}");
}
