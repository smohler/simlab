//! The pools and their prices, worked by hand on the default facility. The rules built on them
//! are tested through the full engine in `tests/it/textbook/priced/`.

use super::pools::{Pools, FLOOR};
use crate::demand::DemandEvent;
use crate::engine::core::{EntryIds, ExpView, Job, LabState, Layout, NodeId, Servers, Visit};
use crate::graph::{Graph, NodeCapacity, NodeDuration, NodeTraits, MEASUREMENT_TRAITS, STORAGE_TRAITS};
use crate::parameters::Parameters;
use crate::paths::plan::{Plan, PlanStep, PlatePlan};
use crate::paths::work::Progress;
use std::sync::Arc;

const MULTI: NodeTraits = NodeTraits { capacity: NodeCapacity::MultiSample, duration: NodeDuration::ShortDuration };

fn facility() -> Graph {
    Graph::build(&Parameters::default())
}

fn class(graph: &Graph, traits: NodeTraits) -> Vec<NodeId> {
    graph.nodes.iter().filter(|n| n.traits == traits).map(|n| n.id).collect()
}

/// On a lab that states no types a pool is a class: one per class but the trash.
#[test]
fn an_untyped_lab_has_one_pool_per_class() {
    let graph = facility();
    let pools = Pools::new(&graph);
    let mut classes: Vec<NodeTraits> = Vec::new();
    for t in graph.nodes.iter().map(|n| n.traits).filter(|t| t.capacity != NodeCapacity::Trash) {
        if !classes.contains(&t) {
            classes.push(t);
        }
    }
    assert_eq!(pools.len(), classes.len());
    let multi = pools.of(MULTI, Some("Any name")).expect("the default lab has Multi/Short handlers");
    assert_eq!(pools.members(multi), class(&graph, MULTI), "a name no instrument declares is served by the untyped ones, here all");
}

/// Types narrow a class: a step naming "A" is served by the A instruments and the untyped ones,
/// a step naming none by the whole class, and a step naming an undeclared type by the untyped.
#[test]
fn a_typed_class_splits_into_one_pool_per_type() {
    let mut graph = facility();
    let m = class(&graph, MULTI);
    assert!(m.len() >= 3, "precondition: three or more Multi/Short handlers");
    graph.nodes[m[0]].instrument_type = Some("Handler A".into());
    graph.nodes[m[1]].instrument_type = Some("Handler B".into());
    let pools = Pools::new(&graph);
    let members = |kind: Option<&str>| pools.members(pools.of(MULTI, kind).expect("a pool")).to_vec();
    let untyped: Vec<NodeId> = m[2..].to_vec();
    assert_eq!(members(None), m);
    assert_eq!(members(Some(" handler a ")), [vec![m[0]], untyped.clone()].concat(), "types compare as a person reads them");
    assert_eq!(members(Some("Handler B")), [vec![m[1]], untyped.clone()].concat());
    assert_eq!(members(Some("Handler C")), untyped);
}

/// A 30-minute entry queued at one Multi/Short handler and another handler down for 12 minutes:
/// `W` = 30 / the handlers that are up (the down one is not available), the only work in the
/// lab, so the handlers' price is `FLOOR + 1` and every other pool's `FLOOR`. With nothing
/// anywhere every price is 1.
#[test]
fn the_busiest_pool_costs_one_more_than_the_floor() {
    let graph = facility();
    let (layout, mut servers) = (Layout::new(&graph), Servers::new(graph.nodes.len()));
    let (pools, m) = (Pools::new(&graph), class(&graph, MULTI));
    let idle = LabState { graph: &graph, servers: &servers, layout: &layout, carriers: &[] };
    assert!((0..pools.len()).all(|p| pools.prices(&idle, 0.0).of(p) == 1.0), "no work anywhere: every price is 1");
    let job = Job { exp: 0, step: 0, visit: Visit::Process, plate: None, plates: 1, time_sensitive: false, attempts: 0, from: 0 };
    servers.list[m[0]].join(job.enter(EntryIds::default().issue(), 0.0, 30.0));
    servers.list[m[1]].down(12.0);
    let lab = LabState { graph: &graph, servers: &servers, layout: &layout, carriers: &[] };
    let multi = pools.of(MULTI, None).expect("handlers");
    let up = (m.len() - 1) as f64;
    assert_eq!(pools.clearing(&lab, 0.0)[multi], 30.0 / up, "the down handler is not available, so not counted");
    let prices = pools.prices(&lab, 0.0);
    assert_eq!(prices.of(multi), FLOOR + 1.0);
    assert!((0..pools.len()).filter(|&p| p != multi).all(|p| prices.of(p) == FLOOR));
}

fn step(class: NodeTraits, plates: &[u16], deps: &[u16], minutes: f64) -> PlanStep {
    PlanStep { class, plates: plates.to_vec(), deps: deps.to_vec(), minutes, declared: true, own_time: false, max_wait: None, spread: None, instrument_type: None, window: Default::default() }
}

/// With the handlers at `FLOOR + 1` and the rest at `FLOOR`: two plates, a 10-minute batch (the
/// handlers), a 20-minute incubation of each, retrieval 3 and return 1 per plate. Fresh, the key
/// is 1.05 x 10 + 0.05 x 40 + 0.05 x 8 = 12.9; with the batch and one incubation done and one
/// plate retrieved, 0.05 x 20 + 0.05 x 5 = 1.25.
#[test]
fn the_key_prices_each_pools_remaining_work() {
    let graph = facility();
    let (layout, mut servers) = (Layout::new(&graph), Servers::new(graph.nodes.len()));
    let job = Job { exp: 0, step: 0, visit: Visit::Process, plate: None, plates: 1, time_sensitive: false, attempts: 0, from: 0 };
    servers.list[class(&graph, MULTI)[0]].join(job.enter(EntryIds::default().issue(), 0.0, 30.0));
    let lab = LabState { graph: &graph, servers: &servers, layout: &layout, carriers: &[] };
    let pools = Pools::new(&graph);
    let prices = pools.prices(&lab, 0.0);
    let ends = PlatePlan { retrieve_min: 3.0, return_min: 1.0, measured: false, trash_after: None, own_retrieve: false, own_return: false };
    let plan = Arc::new(Plan { steps: vec![step(MULTI, &[0, 1], &[], 10.0), step(MEASUREMENT_TRAITS, &[0, 1], &[0], 20.0)], plates: vec![ends.clone(), ends] });
    let mut v = ExpView::new(&DemandEvent::default(), Arc::clone(&plan), None, &layout);
    assert!((prices.key(&v) - 12.9).abs() < 1e-9, "fresh: {}", prices.key(&v));
    let mut done = Progress::new(&plan);
    done.complete(&plan, 0, 2);
    done.complete(&plan, 1, 1);
    done.retrieved[0] = true;
    v.refresh(&done, &layout);
    assert!((prices.key(&v) - 1.25).abs() < 1e-9, "part done: {}", prices.key(&v));
    assert_eq!(prices.step(STORAGE_TRAITS, None), FLOOR);
}
