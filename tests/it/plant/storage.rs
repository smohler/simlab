//! Issue #37: each storage instrument holds its own number of plates.

use crate::harness::run;

/// A 1-plate hotel and a 3-plate incubator (the run's storage_capacity stays at its 50), and
/// one 30-minute imager.
const LAB: &str = r#"
[lab]
name = "Storage"
[[bench]]
name = "Bench"
instruments = [
  { name = "Hotel", capacity = "single", duration = "short", processing_time = 1.0, holds = 1 },
  { name = "Incubator", capacity = "single", duration = "short", processing_time = 1.0, holds = 3 },
  { name = "Imager", capacity = "single", duration = "long", processing_time = 30.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// Five one-plate experiments at 0: four slots in all, so four are admitted at once and the
/// fifth waits for the first plate back; no storage instrument ever holds more than it says.
#[test]
fn each_storage_instrument_holds_its_own_number() {
    let one = r#"{"samples":1,"measure":[],"steps":[{"kind":"incubate","samples":[0],"deps":[]}]}"#;
    let r = run("fcfs", LAB, &format!(r#"{{"experiments":[{}]}}"#, [one; 5].join(",")));
    let mut backlog: Vec<f64> = r.results.experiments.iter().map(|o| o.backlog_time).collect();
    backlog.sort_by(f64::total_cmp);
    assert_eq!(backlog[..4], [0.0; 4]);
    assert!(backlog[4] > 0.0, "the fifth waits for room: {backlog:?}");
}

/// `holds` belongs on a storage instrument, and is at least one plate.
#[test]
fn holds_is_for_storage_only() {
    let wrong = LAB.replace(r#"processing_time = 30.0 }"#, r#"processing_time = 30.0, holds = 2 }"#);
    assert!(lab_manifest::parse(&wrong).unwrap_err().to_string().contains("holds is for a storage instrument"));
    assert!(lab_manifest::parse(&LAB.replace("holds = 1", "holds = 0")).is_err());
}
