use super::*;
use crate::graph::{NodeCapacity, NodeDuration, NodeTraits};

/// An incubator (Single/Long), a Single/Short plate reader and a Multi/Long stacker reader, with
/// `measure` as given in its `[lab]` table.
fn graph(measure: &str) -> (Graph, Parameters) {
    let text = format!(
        "[lab]\n{measure}\n[[bench]]\nname = \"B\"\ninstruments = [{{ name = \"S\", capacity = \"storage\" }}, \
         {{ name = \"I\", type = \"Incubator\", capacity = \"single\", duration = \"long\" }}, \
         {{ name = \"R\", type = \"Plate reader\", capacity = \"single\", duration = \"short\" }}, \
         {{ name = \"K\", type = \"Stacker reader\", capacity = \"multi\", duration = \"long\" }}, {{ name = \"T\", capacity = \"trash\" }}]"
    );
    let m = lab_manifest::parse(&text).expect("test manifest");
    let mut p = Parameters::default();
    crate::graph::lab::apply(&mut p, &m);
    (Graph::from_lab(&m, &p).expect("test lab"), p)
}

fn drawn(p: &Parameters) -> ExperimentDag {
    let p = Parameters { total_experiments: 1, samples_max: 3, steps_max: 2, ..p.clone() };
    (*crate::demand::generate(&p, 5)[0].dag.clone().expect("a drawn plan")).clone()
}

/// Over many streams the measurement lands on each named type, in its own class, and never on
/// the incubator; its minutes are restated from the Single/Long bin into that class's.
#[test]
fn a_measurement_takes_one_of_the_named_types_and_its_class() {
    let (g, p) = graph("measure = [\"Plate reader\", \"Stacker reader\"]");
    let dag = drawn(&p);
    let m = dag.steps.len() - 2;
    let mut seen = Vec::new();
    for stream in 0..200 {
        let out = name_measurement(&dag, &g, &p, stream).expect("the lab names measuring types");
        let s = &out.steps[m];
        let want = match s.instrument_type.as_deref() {
            Some("Plate reader") => NodeTraits::new(NodeCapacity::SingleSample, NodeDuration::ShortDuration),
            Some("Stacker reader") => NodeTraits::new(NodeCapacity::MultiSample, NodeDuration::LongDuration),
            other => panic!("measured on {other:?}"),
        };
        assert_eq!(s.kind, want);
        let scale = want.processing_time(&p) / MEASUREMENT_TRAITS.processing_time(&p);
        assert!((s.duration - dag.steps[m].duration * scale).abs() < 1e-9);
        assert_eq!(out.steps[..m].iter().map(|s| s.kind).collect::<Vec<_>>(), dag.steps[..m].iter().map(|s| s.kind).collect::<Vec<_>>());
        seen.push(s.kind);
    }
    assert!(seen.iter().any(|k| k.capacity == NodeCapacity::SingleSample) && seen.iter().any(|k| k.capacity == NodeCapacity::MultiSample));
}

/// A lab that names no measuring type, and a file's plan, change nothing.
#[test]
fn without_the_setting_or_on_a_file_plan_nothing_changes() {
    let (g, p) = graph("");
    assert!(name_measurement(&drawn(&p), &g, &p, 1).is_none());
    let (g, p) = graph("measure = [\"Plate reader\"]");
    let file = ExperimentDag { drawn: false, ..drawn(&p) };
    assert!(name_measurement(&file, &g, &p, 1).is_none());
}

fn week(p: &Parameters) -> Vec<DemandEvent> {
    crate::demand::generate(&Parameters { total_experiments: 12, samples_max: 3, steps_max: 2, ..p.clone() }, 5)
}

/// A named week is named once: naming it again moves neither the type nor the minutes (a run on
/// a week that sizing or the preview already named must not restate its minutes a second time).
#[test]
fn a_named_week_is_not_named_again() {
    let (g, p) = graph("measure = [\"Plate reader\", \"Stacker reader\"]");
    let once = name_week(&week(&p), &g, &p, 9);
    let twice = name_week(&once, &g, &p, 9);
    let measurement = |w: &[DemandEvent]| w.iter().map(|e| e.dag.as_deref().map(|d| (d.measurement_type().map(str::to_string), d.steps[d.steps.len() - 2].duration))).collect::<Vec<_>>();
    assert!(once.iter().all(|e| e.dag.as_deref().is_some_and(|d| d.measurement_type().is_some())));
    assert_eq!(measurement(&once), measurement(&twice));
}

/// The week is named experiment by experiment from the run's own stream: exactly what
/// [`for_run`] names for each experiment when the run starts.
#[test]
fn a_week_is_named_as_each_experiment_is_for_its_run() {
    let (g, p) = graph("measure = [\"Plate reader\", \"Stacker reader\"]");
    let week = week(&p);
    for (e, named) in week.iter().zip(name_week(&week, &g, &p, 9)) {
        let run = for_run(e.dag.as_deref().expect("a plan"), &g, &p, 9, e.experiment_id).expect("named");
        let m = run.steps.len() - 2;
        let named = named.dag.expect("a plan");
        assert_eq!((named.measurement_type(), named.measurement_class(), named.steps[m].duration), (run.measurement_type(), run.measurement_class(), run.steps[m].duration));
    }
}
