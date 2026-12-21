//! Issue #37: each storage instrument holds its own number of plates. Storage is its own
//! capacity (`capacity = "storage"`), so a Single/Short instrument beside it is a processing
//! instrument whose plates are served, never stored.

use crate::harness::{params, run};
use simlab::graph::{NodeRole, SINGLE_SHORT_TRAITS};

/// A 1-plate hotel and a 3-plate incubator (the run's storage_capacity stays at its 50), and
/// one 30-minute imager.
const LAB: &str = r#"
[lab]
name = "Storage"
[[bench]]
name = "Bench"
instruments = [
  { name = "Hotel", capacity = "storage", processing_time = 1.0, holds = 1 },
  { name = "Incubator", capacity = "storage", processing_time = 1.0, holds = 3 },
  { name = "Imager", capacity = "single", duration = "long", processing_time = 30.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// Five one-plate experiments at 0: four slots in all, so four are admitted at once and the
/// fifth waits for the first plate back; no storage instrument ever holds more than it says.
#[test]
fn each_storage_instrument_holds_its_own_number() {
    let one = r#"{"samples":1,"measure":[],"steps":[{"kind":"Single/Long","samples":[0],"deps":[]}]}"#;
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

/// A one-plate store, a Single/Short reader that reads one plate in 4 minutes, a 30-minute imager
/// that measures, and a bin.
const READER: &str = r#"
[lab]
name = "Reader"
[[bench]]
name = "Bench"
instruments = [
  { name = "Store", capacity = "storage", processing_time = 1.0, holds = 1 },
  { name = "Reader", capacity = "single", duration = "short", processing_time = 4.0 },
  { name = "Imager", capacity = "single", duration = "long", processing_time = 30.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// A Single/Short instrument is a processing instrument, and storage is still storage. Two
/// one-plate experiments at 0, each read (Single/Short) then measured: each plate is SERVED at the
/// reader for its own 4 minutes and starts and ends at the store, never at the reader; and the
/// store's one slot is the only room, so the second experiment waits for the first plate back
/// (the reader offers no slot). Fails before storage had its own capacity: the reader WAS
/// storage, and `capacity = "storage"` did not parse.
#[test]
fn a_single_short_reader_serves_its_plates_and_the_store_stores_them() {
    let one = r#"{"samples":1,"steps":[{"kind":"Single/Short","samples":[0],"deps":[]}]}"#;
    let r = run("fcfs", READER, &format!(r#"{{"experiments":[{one},{one}]}}"#));
    let reader = r.graph.nodes.iter().find(|n| n.name.as_deref() == Some("Reader")).expect("the reader");
    assert!(!reader.traits.is_storage() && reader.traits.role() == NodeRole::Processing, "{:?}", reader.traits);
    let reads = r.at("Reader");
    assert_eq!(reads.len(), 2, "each plate is read once: {reads:?}");
    assert!(reads.iter().all(|w| w.end - w.start == 4.0), "the reader's own minutes: {reads:?}");
    for e in 0..2 {
        let path = r.path(e);
        assert_eq!((path[0].as_str(), path[path.len() - 1].as_str()), ("Store", "Store"), "{path:?}");
        assert_eq!(path[1..path.len() - 1], ["Reader", "Imager"], "{path:?}");
    }
    let backlog: Vec<f64> = r.results.experiments.iter().map(|o| o.backlog_time).collect();
    assert!(backlog[0] == 0.0 && backlog[1] > 0.0, "one slot, the store's: {backlog:?}");
}

/// A generated week whose mix weights only Single/Short runs every processing step on the
/// reader, and every plate still retrieves from and returns to the store.
#[test]
fn a_generated_week_of_single_short_steps_runs_them_on_the_reader() {
    let m = lab_manifest::parse(&READER.replace(", holds = 1", "")).expect("lab");
    let mut p = simlab::parameters::Parameters { total_experiments: 20, samples_max: 2, steps_max: 3, class_mix: [0.0, 0.0, 0.0, 1.0], ..params("fcfs") };
    let (g, events) = simlab::labweek::scenario(&m, &mut p, 5).expect("the lab holds every weighted class");
    let steps = events.iter().flat_map(|e| e.dag.as_deref().expect("a plan").steps.clone()).filter(|s| s.kind == SINGLE_SHORT_TRAITS).count();
    assert!(steps >= 20, "precondition: a Single/Short step per experiment at least, got {steps}");
    let results = simlab::engine::run(&g, &p, &events, 5, &*simlab::scheduler::from_name("fcfs"));
    let rows = simlab::report::schedule::rows(&results, &g);
    let at = |name: &str| rows.iter().filter(|w| w.instrument.as_deref() == Some(name)).count();
    assert!(at("Reader") >= steps, "every Single/Short step is served at the reader: {} visits, {steps} steps", at("Reader"));
    for dot in results.experiments.iter().flat_map(|e| &e.path.dots) {
        let name = |n: Option<&usize>| n.and_then(|&n| g.nodes[n].name.clone());
        assert_eq!((name(dot.steps.first()).as_deref(), name(dot.steps.last()).as_deref()), (Some("Store"), Some("Store")));
    }
}
