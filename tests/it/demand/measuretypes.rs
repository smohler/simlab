//! A lab names the types that measure a generated experiment (`[lab] measure`, #122).
//!
//! The lab: a store, an incubator (Single/Long, the only one of its class), a Single/Short plate
//! reader, a Multi/Long stacker reader, a Multi/Short liquid handler and a bin. The step mix weights
//! only Multi/Short, so no processing step is Single/Long, Single/Short or Multi/Long: every visit
//! to the incubator or either reader is a measurement. Without the setting every measurement is
//! the incubator's (Single/Long, untyped); with it, never, and both readers measure, the stacker
//! taking each experiment's measured plates together and the plate reader one at a time.

use simlab::graph::Graph;
use simlab::parameters::Parameters;
use simlab::report::schedule::Row;

const LAB: &str = r#"
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "storage", processing_time = 1.0 },
  { name = "Incubator", type = "Incubator", capacity = "single", duration = "long", processing_time = 30.0 },
  { name = "Reader", type = "Plate reader", capacity = "single", duration = "short", processing_time = 3.0 },
  { name = "Stacker", type = "Stacker reader", capacity = "multi", duration = "long", processing_time = 20.0 },
  { name = "Handler", type = "Liquid handler", capacity = "multi", duration = "short", processing_time = 10.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// A generated week of `n` experiments of up to 3 plates on the lab with `head` above its benches,
/// run by fcfs: the facility, the parameters and the timetable.
fn week(head: &str, n: usize) -> (Graph, Vec<Row>) {
    let m = lab_manifest::parse(&format!("{head}{LAB}")).expect("lab");
    let mut p = Parameters { total_experiments: n, samples_max: 3, steps_max: 2, class_mix: [0.0, 1.0, 0.0, 0.0], ..crate::harness::params("fcfs") };
    let (g, events) = simlab::labweek::scenario(&m, &mut p, 9).expect("a runnable week");
    let results = simlab::engine::run(&g, &p, &events, 9, &*simlab::scheduler::from_name("fcfs"));
    let rows = simlab::report::schedule::rows(&results, &g);
    (g, rows)
}

fn visits<'a>(rows: &'a [Row], name: &str) -> Vec<&'a Row> {
    rows.iter().filter(|r| r.instrument.as_deref() == Some(name)).collect()
}

/// Without `measure`, the generated measurement is Single/Long, untyped: the incubator measures
/// and neither reader is visited, as before the setting existed.
#[test]
fn without_the_setting_the_measurement_is_single_long() {
    let (_, rows) = week("", 40);
    assert!(!visits(&rows, "Incubator").is_empty(), "the incubator measures");
    assert!(visits(&rows, "Reader").is_empty() && visits(&rows, "Stacker").is_empty());
}

/// With `measure = ["Plate reader", "Stacker reader"]` the incubator never measures, both readers
/// do (a single-plate and a multi-plate class), and the stacker serves an experiment's measured
/// plates as one entry. Fails before the setting existed (`measure` did not parse).
#[test]
fn with_the_setting_only_the_named_types_measure() {
    let (g, rows) = week("[lab]\nmeasure = [\"Plate reader\", \"Stacker reader\"]\n", 40);
    assert!(g.measures(), "the lab measures on its named types");
    assert!(visits(&rows, "Incubator").is_empty(), "an incubator never measures");
    let (reads, stacks) = (visits(&rows, "Reader"), visits(&rows, "Stacker"));
    assert!(!reads.is_empty() && !stacks.is_empty(), "both types measure: {} reads, {} stacker visits", reads.len(), stacks.len());
    let together = |e: usize| {
        let mine: Vec<&&Row> = stacks.iter().filter(|r| r.experiment_id == e).collect();
        mine.windows(2).all(|w| (w[0].start, w[0].end) == (w[1].start, w[1].end))
    };
    assert!(stacks.iter().all(|r| together(r.experiment_id)), "a stacker reads an experiment's plates together");
    assert!(stacks.iter().any(|r| stacks.iter().filter(|s| s.experiment_id == r.experiment_id).count() > 1), "precondition: some stacker read holds several plates");
}

/// A lab whose only named measuring type is a Single/Short reader runs a generated week with no
/// Single/Long measurement at all.
#[test]
fn a_single_short_reader_alone_measures_a_generated_week() {
    let (_, rows) = week("[lab]\nmeasure = [\"Plate reader\"]\n", 30);
    assert!(visits(&rows, "Incubator").is_empty() && visits(&rows, "Stacker").is_empty());
    let reads = visits(&rows, "Reader");
    assert!(!reads.is_empty());
    assert!(reads.iter().all(|r| r.end - r.start > 0.0), "{reads:?}");
}

/// A file's experiment states its measurement's class (`measure_kind`) beside its type: measured
/// on the Single/Short plate reader for the reader's own 3 minutes, never on the incubator. Fails
/// before the field existed (a file's measurement was always Single/Long).
#[test]
fn a_file_measures_on_the_class_it_names() {
    let one = r#"{"samples":1,"measure_kind":"Single/Short","measure_type":"Plate reader","steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]}"#;
    let r = crate::harness::run("fcfs", LAB, &format!(r#"{{"experiments":[{one},{one}]}}"#));
    assert!(r.rows.iter().all(|w| w.instrument.as_deref() != Some("Incubator")));
    let reads = r.at("Reader");
    assert!(reads.len() == 2 && reads.iter().all(|w| w.end - w.start == 3.0), "{reads:?}");
    let bad = r#"{"experiments":[{"samples":1,"measure_kind":"storage","steps":[{"kind":"Multi/Short","samples":[0],"deps":[]}]}]}"#;
    let mut p = crate::harness::params("fcfs");
    let e = simlab::protocol::scenario(&mut p, bad, Some(&lab_manifest::parse(LAB).unwrap()), 1).unwrap_err();
    assert!(e.contains("measure_kind 'storage' is not a class that measures"), "{e}");
}

/// A generated week saved as a file states each measurement's type and class as its run takes them
/// (#130), in that type's own minutes, so the file runs exactly as the week it came from. Before,
/// the file named no measuring type, measured at Single/Long, and its run sent every measurement to
/// the incubator.
#[test]
fn a_saved_week_states_the_measurement_its_run_takes() {
    let m = lab_manifest::parse(&format!("[lab]\nmeasure = [\"Plate reader\", \"Stacker reader\"]\n{LAB}")).expect("lab");
    let mut p = Parameters { total_experiments: 30, samples_max: 3, steps_max: 2, class_mix: [0.0, 1.0, 0.0, 0.0], ..crate::harness::params("fcfs") };
    let (g, events) = simlab::labweek::scenario(&m, &mut p, 9).expect("a runnable week");
    let sub = simlab::protocol::export::week(&events, (&g, &p), 9).expect("the week exports");
    let class = |t: Option<&str>| g.nodes.iter().find(|n| n.instrument_type.as_deref() == t).map(|n| simlab::protocol::class_label(n.traits));
    for e in &sub.experiments {
        assert!(matches!(e.measure_type.as_deref(), Some("Plate reader" | "Stacker reader")), "{:?}", e.measure_type);
        let kind = e.measure_kind.as_deref().map(|k| simlab::protocol::class_label(simlab::protocol::kind_from_name(k).expect("a class")));
        assert_eq!(kind, class(e.measure_type.as_deref()));
    }
    let back = simlab::protocol::from_json(&simlab::protocol::export::to_text(&sub), &p, 9).expect("the saved week loads");
    let run = |w: &[simlab::demand::DemandEvent]| simlab::report::schedule::rows(&simlab::engine::run(&g, &p, w, 9, &*simlab::scheduler::from_name("fcfs")), &g);
    let at = |rows: Vec<Row>| rows.into_iter().map(|r| (r.experiment_id, r.instrument, r.start, r.end)).collect::<Vec<_>>();
    assert_eq!(at(run(&back)), at(run(&events)));
}
