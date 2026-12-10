//! `Results.class_use` splits `facility_utilization` by instrument class without moving it.
//!
//! Both come from the same merged spans over the same active span, so the instrument-weighted
//! mean of the classes' `busy_pct` must be the facility figure, on a random layout and on a
//! declared lab; a class's own figure is what a user reads to see which instrument limits a lab.

use simlab::engine::Results;
use simlab::graph::Graph;
use simlab::parameters::Parameters;
use simlab::{demand, engine, scheduler};

const SMALL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/labs/small.toml");

fn weighted_mean(r: &Results) -> f64 {
    let n: usize = r.class_use.iter().map(|c| c.instruments).sum();
    r.class_use.iter().map(|c| c.busy_pct * c.instruments as f64).sum::<f64>() / n as f64
}

fn check(r: &Results, graph: &Graph) {
    assert_eq!(r.class_use.iter().map(|c| c.instruments).sum::<usize>(), graph.nodes.len());
    assert!(r.facility_utilization > 1.0, "a run that does work: {}", r.facility_utilization);
    let mean = weighted_mean(r);
    assert!((mean - r.facility_utilization).abs() < 1e-9, "{mean} vs {}", r.facility_utilization);
    assert!(r.class_use.iter().all(|c| (0.0..=100.0 + 1e-9).contains(&c.busy_pct)), "{:?}", r.class_use);
}

#[test]
fn on_a_random_layout_the_classes_average_to_the_facility_figure() {
    let p = Parameters { total_experiments: 300, ..Parameters::default() };
    let graph = Graph::build(&p);
    let r = engine::run(&graph, &p, &demand::generate(&p, 4), 4, &scheduler::Fcfs);
    check(&r, &graph);
    assert!(r.class_use.len() >= 4, "{:?}", r.class_use);
}

#[test]
fn on_a_declared_lab_the_classes_average_to_the_facility_figure() {
    let m = lab_manifest::parse(&std::fs::read_to_string(SMALL).unwrap()).unwrap();
    let mut p = Parameters { total_experiments: 300, ..Parameters::default() };
    let (graph, events) = simlab::labweek::scenario(&m, &mut p, 4).unwrap();
    let r = engine::run(&graph, &p, &events, 4, &scheduler::Fcfs);
    check(&r, &graph);    types_average_to_their_class(&r);
}

/// small.toml types every Single/Long and Multi instrument, so several classes split. Every
/// instrument is in one row, and a class's rows average, by instrument, to the class's figure.
fn types_average_to_their_class(r: &Results) {
    assert!(r.type_use.len() > r.class_use.len(), "precondition: a class holds two types: {:?}", r.type_use);
    for c in &r.class_use {
        let rows: Vec<_> = r.type_use.iter().filter(|t| t.class == c.class).collect();
        let n: usize = rows.iter().map(|t| t.instruments).sum();
        let mean = rows.iter().map(|t| t.busy_pct * t.instruments as f64).sum::<f64>() / n as f64;
        assert!(n == c.instruments && (mean - c.busy_pct).abs() < 1e-9, "{}: {mean} vs {}", c.class, c.busy_pct);
    }
}
