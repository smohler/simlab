//! A lab with no Single/Long instrument: the measurement station is needed only by work that is
//! measured. An experiment file whose every entry says `"measure": []` has no measurement stage,
//! so it runs on such a lab; one measured entry is refused by its index; a generated week, which
//! measures every experiment, is refused. Each test failed before the lab stopped requiring a
//! Single/Long instrument on its own.

use std::process::Command;

use crate::harness::{params, run};
use simlab::sizing::{grow, Week};
use simlab::{labweek, protocol};

/// Storage, one 10-minute centrifuge (Multi/Short) and a bin: nothing to measure at.
const NO_READER: &str = r#"
[lab]
name = "Spin only"
[[bench]]
name = "Pod"
instruments = [
  { name = "Hotel", capacity = "storage", processing_time = 1.0 },
  { name = "Centrifuge", capacity = "multi", duration = "short", processing_time = 10.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

const SPIN: &str = r#"{"samples":1,"measure":[],"steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]}"#;
/// No `measure`, but its one plate is discarded after the spin: nothing is left to measure.
const SPIN_AND_BIN: &str = r#"{"samples":1,"trash":[0],"steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]}"#;
const SPIN_AND_READ: &str = r#"{"samples":1,"steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]}"#;

fn file(entries: &[&str]) -> String {
    format!(r#"{{"experiments":[{}]}}"#, entries.join(","))
}

/// Three unmeasured spins through the full engine, one discarding its plate: each is retrieved
/// and spun, two plates go back to the hotel and one to the bin, and the lab has no
/// Single/Long instrument for any of them to visit.
#[test]
fn unmeasured_work_runs_on_a_lab_with_no_single_long_instrument() {
    let r = run("fcfs", NO_READER, &file(&[SPIN, SPIN, SPIN_AND_BIN]));
    assert_eq!(r.results.completed, 3);
    assert_eq!(r.at("Centrifuge").len(), 3);
    assert_eq!(r.at("Bin").len(), 1);
}

/// The second entry is measured: the refusal names it, and the lab is not refused for the others.
#[test]
fn one_measured_entry_is_refused_by_name() {
    let lab = lab_manifest::parse(NO_READER).unwrap();
    let e = protocol::scenario(&mut params("fcfs"), &file(&[SPIN, SPIN_AND_READ]), Some(&lab), 1).expect_err("entry 1 is measured");
    assert_eq!(e, "experiment 1: the measurement needs a Single/Long instrument, and this lab has none");
}

/// A generated week measures every experiment, so it still needs a Single/Long instrument even
/// when its step mix asks for none.
#[test]
fn a_generated_week_still_needs_a_single_long_instrument() {
    let lab = lab_manifest::parse(NO_READER).unwrap();
    let mut p = params("fcfs");
    p.class_mix = [0.0, 1.0, 0.0, 0.0];
    let e = labweek::scenario(&lab, &mut p, 1).expect_err("every generated experiment is measured");
    assert!(e.contains("single/long") && e.contains(r#""measure": []"#), "the refusal names both remedies: {e}");
}

/// The CLI builds the lab before it reads the file: `--lab` with `--experiments` runs too.
#[test]
fn the_cli_runs_an_unmeasured_file_on_the_lab() {
    let dir = std::env::temp_dir().join(format!("simlab-unmeasured-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (lab, exp) = (dir.join("lab.toml"), dir.join("exp.json"));
    std::fs::write(&lab, NO_READER).unwrap();
    std::fs::write(&exp, file(&[SPIN, SPIN])).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_simlab")).args(["--lab", lab.to_str().unwrap(), "--experiments", exp.to_str().unwrap()]).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

/// `--size-lab` starts from one of each kind the week asks for: storage, the centrifuge and trash,
/// and no Single/Long, which no unmeasured entry visits.
#[test]
fn sizing_an_unmeasured_week_starts_without_a_single_long_instrument() {
    let (p, text) = (params("fcfs"), file(&[SPIN, SPIN]));
    let week = Week { params: &p, experiments: Some(&text), lab: None, seed: 1 };
    let first = grow::rung(&week, &[]).expect("the starting lab runs");
    let names: Vec<&str> = first.kinds.iter().map(|k| k.name.as_str()).collect();
    assert_eq!(names, ["Storage", "Multi/Short", "Trash"]);
}
