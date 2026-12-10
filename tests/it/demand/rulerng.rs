//! Rebuild slice 1 (audit P14): the routing rule never changes a GENERATED workload.
//!
//! `greedy` drew its instrument pick from each experiment's walk rng, the stream that also
//! draws the walk's trash, measurement and step-class choices, so merely selecting it moved
//! the visit count (3409 against fcfs's 3422 on the default config at seed 42) even where
//! there was nothing to choose. `random`, its new name, draws from its own salted stream
//! (`scheduler::rng`). `textbook::basic::random` pins the same property on an experiment file;
//! this pins it on generated demand, where the walk draws the class of every step.
//!
//! Failed on the code before the change: with random's pick moved back onto the walk rng,
//! the visit totals at every seed differ from fcfs's (checked by hand at slice 1).

use simlab::graph::Graph;
use simlab::parameters::Parameters;
use simlab::{demand, engine, scheduler};
use std::collections::BTreeMap;

/// One instrument of each class, so no rule has a choice to make. No `processing_time`:
/// each instrument draws its class's default time, so a shifted rng would also show there.
const ONE_EACH: &str = r#"
[lab]
name = "one of each"
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "single", duration = "short" },
  { name = "Read",  capacity = "single", duration = "long" },
  { name = "Batch", capacity = "multi",  duration = "short" },
  { name = "Hold",  capacity = "multi",  duration = "long" },
  { name = "Bin",   capacity = "trash" },
]
"#;

/// Visits per instrument class (the class mix) and total visit minutes, for `rule` at `seed`.
fn workload(rule: &str, seed: u64) -> (BTreeMap<String, usize>, f64) {
    let p = Parameters { scheduler_type: rule.into(), fail_rate: 0.0, total_experiments: 150, ..Default::default() };
    let g = Graph::from_lab(&lab_manifest::parse(ONE_EACH).expect("lab"), &p).expect("walkable");
    let r = engine::run(&g, &p, &demand::generate(&p, seed), seed, &*scheduler::from_name(rule));
    let mut mix = BTreeMap::new();
    let mut minutes = 0.0;
    for d in r.experiments.iter().flat_map(|e| e.path.dots.iter()) {
        for (i, &node) in d.steps.iter().enumerate() {
            *mix.entry(format!("{:?}", g.nodes[node].traits)).or_insert(0) += 1;
            minutes += d.departures[i] - d.arrivals[i] - d.idles[i];
        }
    }
    (mix, minutes)
}

/// **Property:** on a lab with nothing to choose, `random` and `fcfs` (deterministic, never
/// draws) are handed the same workload at the same seed: the same visits to each class, and
/// the same minutes of work. Compares two runs; records no value.
#[test]
fn random_routing_never_changes_a_generated_workload() {
    let g = Graph::from_lab(&lab_manifest::parse(ONE_EACH).expect("lab"), &Parameters::default()).expect("walkable");
    let mut classes: Vec<String> = g.nodes.iter().map(|n| format!("{:?}", n.traits)).collect();
    classes.sort();
    classes.dedup();
    assert_eq!(classes.len(), g.nodes.len(), "precondition: one instrument per class");
    for seed in 1..=5 {
        let (rand_mix, rand_min) = workload("random", seed);
        let (fcfs_mix, fcfs_min) = workload("fcfs", seed);
        assert!(rand_mix.values().sum::<usize>() > 150, "precondition (seed {seed}): every experiment walked");
        assert_eq!(rand_mix, fcfs_mix, "seed {seed}: the class mix must not depend on the rule");
        assert!((rand_min - fcfs_min).abs() < 1e-6, "seed {seed}: work minutes {rand_min} vs {fcfs_min}");
    }
}
