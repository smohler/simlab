//! GO/NO-GO for the planner: **no `Devices` in scope in this file**, and none reachable from
//! anything it calls. A planner that needed a transport to say what an experiment needs would
//! not be a planner.
//!
//! Rebuild slice 4 deleted the `Route` tests that were here: they planned the drawn walk, which
//! is gone. What replaces them pins the drawn plan's figures as they reach a [`Plan`].

use super::*;
use crate::graph::{DEFAULT_PROCESSING_TYPES, Graph};
use crate::parameters::Parameters;
use crate::paths::dag::ExperimentDag;
use rand::SeedableRng;

fn drawn(params: &Parameters, seed: u64) -> ExperimentDag {
    draw::draw(4, 3, params, &mut rand::rngs::StdRng::seed_from_u64(seed))
}

/// On a statistical graph a drawn figure is carried unchanged and is not "declared": a step's
/// minutes, the measurement's, and each plate's staging + retrieval and return.
#[test]
fn a_drawn_plan_carries_its_figures_unchanged_on_a_statistical_graph() {
    let params = Parameters { trash_probability: 0.0, ..Default::default() };
    let graph = Graph::build(&params);
    let dag = drawn(&params, 3);
    let plan = Plan::from_dag(&dag, &graph, &params);
    let n = dag.steps.len();
    for (p, s) in plan.steps.iter().zip(&dag.steps[1..n - 2]) {
        assert_eq!((p.minutes, p.declared, p.class), (s.duration, false, s.kind));
    }
    assert_eq!(plan.steps.last().unwrap().minutes, dag.steps[n - 2].duration, "the measurement's drawn minutes");
    let r = dag.retrieve.as_ref().unwrap();
    assert!(plan.plates.iter().enumerate().all(|(i, p)| p.retrieve_min == crate::paths::STAGING_TIME + r[i]));
    assert!(plan.plates.iter().zip(dag.returns.as_ref().unwrap()).all(|(p, &m)| p.return_min == m));
}

/// A discarded plate is discarded after the last processing step naming it, and is not measured.
#[test]
fn a_trashed_plate_ends_at_its_last_step_unmeasured() {
    let params = Parameters { trash_probability: 1.0, ..Default::default() };
    let graph = Graph::build(&params);
    let dag = drawn(&params, 11);
    let plan = Plan::from_dag(&dag, &graph, &params);
    assert_eq!(dag.trash, vec![0, 1, 2, 3], "probability 1 discards every plate");
    assert!(plan.plates.iter().all(|p| !p.measured && p.trash_after.is_some()));
    assert_eq!(plan.steps.len(), dag.steps.len() - 3, "nothing measured, so no measurement step");
    for (p, plate) in plan.plates.iter().enumerate() {
        let t = plate.trash_after.unwrap() as usize;
        assert!(plan.steps[t].plates.contains(&(p as u16)), "plate {p} is not in its trash step");
        assert!(plan.steps[t + 1..].iter().all(|s| !s.plates.contains(&(p as u16))), "plate {p} has a step after its trash");
    }
}

const LAB: &str = r#"
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "single", duration = "short", processing_time = 2.0 },
  { name = "Fast",  capacity = "multi",  duration = "short", processing_time = 4.0 },
  { name = "Slow",  capacity = "multi",  duration = "short", processing_time = 6.0 },
  { name = "Inc",   capacity = "single", duration = "long",  processing_time = 10.0 },
  { name = "Bin", capacity = "trash" },
]
"#;

/// On a declared lab the plan expects what the instrument runs on average: `Plan::minutes_on`
/// gives the drawn figure times the instrument's own mean over its bin's mean, which is the mean
/// of `Plan::served_on`'s draw (`tests/it/cli/lab.rs` pins the spread).
#[test]
fn on_a_lab_the_plan_and_the_walk_time_a_drawn_step_alike() {
    let mut params = Parameters::default();
    let m = lab_manifest::parse(LAB).expect("a valid lab");
    crate::graph::lab::apply(&mut params, &m);
    let graph = Graph::from_lab(&m, &params).expect("builds");
    let dag = ExperimentDag { drawn: true, ..drawn(&params, 5) };
    let plan = Plan::from_dag(&dag, &graph, &params);
    let multi = DEFAULT_PROCESSING_TYPES[0];
    for (i, _) in plan.steps.iter().enumerate().filter(|(_, s)| s.class == multi) {
        for node in graph.nodes_of_traits(multi) {
            let own = node.processing.as_ref().expect("a lab instrument has its own time").mean();
            let expected = dag.steps[i + 1].duration * own / node.traits.processing_time(&params);
            assert!((plan.minutes_on(i, node.id, &graph, &params) - expected).abs() < 1e-9, "step {i} on {}", node.id);
        }
    }
}
