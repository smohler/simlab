//! A generated plan is a function of the PARAMETERS and the SEED only (slice 1-workload).
//!
//! Every generated experiment's plan is drawn at arrival (`paths::plan::draw`), before any
//! instrument is chosen, and each processing step's class is weighted by `Parameters::class_mix`
//! over [Single/Long, Multi/Short, Multi/Long, Single/Short], never by the facility's instrument counts. The
//! counts weighting (the deleted drawn walk's, and this file's first form) made the work depend
//! on the lab, so a user playing with the lab to find the best setup for one experiment was
//! changing the experiment too. Two properties are pinned: (a) the observed shares follow the
//! mix, whatever the lab holds, and (b) the same parameters and seed give identical plans on
//! labs with different class counts, random and declared. (A lab with no trash is refused.)
//!
//! Both fail on the code before the change (checked by reasoning: `weighted` read the lab's
//! counts, so (a) saw the lab's 3:1:0 split under a 1:1:1 mix, and (b) saw different class draws
//! for a 10x10 and a 3x6 layout from the same seed; the trash draw was also skipped without a
//! chute, shifting every later draw of that experiment and the next ones).

use simlab::graph::{Graph, MEASUREMENT_TRAITS, MIX_CLASSES, NodeRole, NodeTraits, SINGLE_SHORT_TRAITS};
use simlab::labweek;
use simlab::parameters::Parameters;
use std::collections::HashMap;

/// How far an observed share may sit from its count-weighted expectation. With the ~10 000
/// processing steps drawn below the standard error of a share is under 0.005.
const TOL: f64 = 0.02;

/// Processing steps per class over every event's plan: the slice between the fixed retrieve
/// stage (index 0) and the fixed measurement and return stages (the last two).
fn step_classes(events: &[simlab::demand::DemandEvent]) -> HashMap<NodeTraits, usize> {
    let mut mix = HashMap::new();
    for e in events {
        let d = e.dag.as_deref().expect("every generated event carries its plan");
        for s in &d.steps[1..d.steps.len() - 2] {
            *mix.entry(s.kind).or_insert(0) += 1;
        }
    }
    mix
}

/// Every observed share within [`TOL`] of weight / sum.
fn assert_follows_mix(mix: &HashMap<NodeTraits, usize>, weights: [f64; 4]) {
    let steps = mix.values().sum::<usize>() as f64;
    assert!(steps > 5000.0, "precondition: enough steps to measure a share, got {steps}");
    let classes = MIX_CLASSES;
    assert_eq!(mix.keys().filter(|k| !classes.contains(k)).count(), 0, "a step names storage or trash: {mix:?}");
    for (class, w) in classes.iter().zip(weights) {
        let (seen, want) = (*mix.get(class).unwrap_or(&0) as f64 / steps, w / weights.iter().sum::<f64>());
        assert!((seen - want).abs() < TOL, "{class:?}: {seen:.3} of steps against {want:.3} of the mix");
    }
}

/// A wide workload, so there are many steps to count.
fn wide(n: usize) -> Parameters {
    Parameters { total_experiments: n, samples_min: 1, samples_max: 3, steps_min: 2, steps_max: 6, ..Default::default() }
}

/// **Property (a):** on a random layout whose instrument counts are uneven, the step classes
/// follow `class_mix` (here 1 : 2 : 1), not the counts.
#[test]
fn a_random_layout_draws_step_classes_in_the_class_mix() {
    let mix = [1.0, 2.0, 1.0, 0.0];
    let p = Parameters { bpa_num: 10, ipb_num: 10, node_type_ratios: [0.15, 0.1, 0.5, 0.15, 0.1, 0.0], class_mix: mix, ..wide(2500) };
    let nodes = Graph::build(&p).nodes;
    let (long, all) = (nodes.iter().filter(|n| n.traits == MEASUREMENT_TRAITS).count(), nodes.iter().filter(|n| matches!(n.traits.role(), NodeRole::Measurement | NodeRole::Processing)).count());
    assert!(long * 3 < all, "precondition: Single/Long holds {long} of {all} instruments, well under its quarter share");
    assert_follows_mix(&step_classes(&simlab::demand::generate(&p, 11)), mix);
}

/// One Multi/Short, three Single/Long and no Multi/Long: the old counts would send
/// three quarters of the steps to the readers and none to the absent class.
const UNEVEN: &str = r#"
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "storage" },
  { name = "Handler", capacity = "multi", duration = "short" },
  { name = "R1", capacity = "single", duration = "long" },
  { name = "R2", capacity = "single", duration = "long" },
  { name = "R3", capacity = "single", duration = "long" },
  { name = "Bin", capacity = "trash" },
]
"#;

/// **Property (a):** on a declared lab the shares are the mix's too, including a share for a
/// class the lab lacks (`labweek::scenario` refuses that by name, so the plans are drawn with
/// `generate`, which never reads the lab).
#[test]
fn a_declared_lab_draws_step_classes_in_the_class_mix() {
    let m = lab_manifest::parse(UNEVEN).expect("lab");
    let mix = [1.0, 1.0, 2.0, 0.0];
    let mut p = Parameters { class_mix: mix, ..wide(2500) };
    simlab::graph::lab::apply(&mut p, &m);
    let g = Graph::from_lab(&m, &p).expect("a walkable lab");
    assert!(labweek::check_classes(&p, &g).is_err(), "precondition: the lab lacks a weighted class");
    let events = simlab::demand::generate(&p, 11);
    assert_follows_mix(&step_classes(&events), mix);
}

/// A lab of every class.
const EVERY: &str = r#"
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "storage" },
  { name = "H1", capacity = "multi", duration = "short" },
  { name = "H2", capacity = "multi", duration = "short" },
  { name = "L1", capacity = "multi", duration = "long" },
  { name = "R1", capacity = "single", duration = "long" },
  { name = "Bin", capacity = "trash" },
]
"#;

/// Every event's arrival and whole plan, as JSON.
fn fingerprint(events: &[simlab::demand::DemandEvent]) -> Vec<(u64, String)> {
    events.iter().map(|e| (e.time.to_bits(), serde_json::to_string(e.dag.as_deref().expect("a plan")).unwrap())).collect()
}

/// **Property (b):** one set of parameters and one seed draw the SAME week on every facility:
/// the 10x10 and 3x6 random layouts, a lab with three Single/Long and no Multi/Long, and a lab
/// with two Multi/Short.
#[test]
fn the_same_parameters_and_seed_draw_the_same_plans_on_every_lab() {
    let p = Parameters { trash_probability: 0.4, ..wide(300) };
    let at = |bpa, ipb, dist| simlab::demand::generate(&Parameters { bpa_num: bpa, ipb_num: ipb, dist_balance: dist, ..p.clone() }, 7);
    let lab = |text: &str| {
        let (m, mut q) = (lab_manifest::parse(text).expect("lab"), p.clone());
        simlab::graph::lab::apply(&mut q, &m);
        simlab::demand::generate(&q, 7)
    };
    let reference = fingerprint(&at(10, 10, 0.0));
    let discards = |e: &simlab::demand::DemandEvent| !e.dag.as_deref().expect("a plan").trash.is_empty();
    assert!(at(10, 10, 0.0).iter().any(discards), "precondition: plates are discarded at 0.4");
    for (name, events) in [("3x6", at(3, 6, 1.0)), ("uneven", lab(UNEVEN)), ("every", lab(EVERY))] {
        assert!(fingerprint(&events) == reference, "{name}: the lab changed the work");
    }
}

/// A lab with a Single/Short plate reader beside its store: one plate at a time, read in minutes.
const READER: &str = r#"
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "storage" },
  { name = "Reader", capacity = "single", duration = "short", processing_time = 4 },
  { name = "Handler", capacity = "multi", duration = "short" },
  { name = "R1", capacity = "single", duration = "long" },
  { name = "Bin", capacity = "trash" },
]
"#;

/// Single/Short is a processing class with a weight of its own, the mix's fourth: given weight,
/// the generator draws Single/Short steps in its share (here 1 : 1 : 0 : 2), and a lab that holds a
/// Single/Short reader is accepted for them. Fails before storage had its own capacity: the mix had
/// three weights and Single/Short was the store, never a step.
#[test]
fn the_generator_draws_single_short_steps_in_their_share_of_the_mix() {
    let m = lab_manifest::parse(READER).expect("lab");
    let mix = [1.0, 1.0, 0.0, 2.0];
    let mut p = Parameters { class_mix: mix, ..wide(2500) };
    simlab::graph::lab::apply(&mut p, &m);
    let g = Graph::from_lab(&m, &p).expect("a walkable lab");
    labweek::check_classes(&p, &g).expect("the lab holds every weighted class");
    let classes = step_classes(&simlab::demand::generate(&p, 11));
    assert!(classes.get(&SINGLE_SHORT_TRAITS).is_some_and(|&n| n > 1000), "{classes:?}");
    assert_follows_mix(&classes, mix);
}

/// A Single/Short weight on a lab with no Single/Short instrument is refused by name, as any
/// weighted class the lab lacks is; storage does not stand in for it.
#[test]
fn a_single_short_weight_without_a_single_short_instrument_is_refused() {
    let m = lab_manifest::parse(EVERY).expect("lab");
    let mut p = Parameters { class_mix: [1.0, 1.0, 1.0, 1.0], ..wide(10) };
    simlab::graph::lab::apply(&mut p, &m);
    let g = Graph::from_lab(&m, &p).expect("a walkable lab");
    let e = labweek::check_classes(&p, &g).expect_err("no Single/Short instrument");
    assert!(e.contains("no Single/Short instrument"), "{e}");
}
