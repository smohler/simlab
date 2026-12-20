//! The plan generator's own tests. Moved with it from `dag.rs`'s inline tests (rebuild slice 4);
//! the two about the default config are inverted, because the default config now declares a
//! plan on every event where it used to declare none.

use super::*;

fn dags(samples_max: usize, steps_max: usize, n: usize) -> Vec<ExperimentDag> {
    let params = Parameters { samples_max, steps_max, ..Default::default() };
    let mut rng = rand::rngs::StdRng::seed_from_u64(17 ^ PLAN_SEED_SALT);
    (0..n).map(|i| draw(1 + i % samples_max, 1 + i % steps_max, &params, &mut rng)).collect()
}

/// The generator must not be degenerate. A single depth means every DAG is
/// the same DAG, all rules tie-break on lowest id, and `distinctall`
/// collapses looking like a scheduler regression.
#[test]
fn two_hundred_dags_span_at_least_three_depths_and_exceed_depth_four() {
    let depths: std::collections::BTreeSet<usize> = dags(8, 6, 200).iter().map(|d| d.depth()).collect();
    assert!(depths.len() >= 3, "only {} distinct depths: {depths:?}", depths.len());
    assert!(*depths.iter().next_back().unwrap() > 4, "max depth {depths:?} never escapes the constant");
}

/// Depth is NOT another name for `steps + 3`: at a fixed round count the
/// concurrent-round draw must still produce more than one depth.
#[test]
fn depth_varies_at_a_fixed_round_count() {
    let params = Parameters { samples_max: 4, steps_max: 6, ..Default::default() };
    let mut rng = rand::rngs::StdRng::seed_from_u64(3 ^ PLAN_SEED_SALT);
    let depths: std::collections::BTreeSet<usize> = (0..200).map(|_| draw(4, 5, &params, &mut rng).depth()).collect();
    assert!(depths.len() > 1, "depth is a function of steps alone: {depths:?}");
    assert!(depths.contains(&8), "a pure chain of 5 rounds must reach steps+3: {depths:?}");
}

/// deps point strictly backwards, which is what makes `depth` one pass.
#[test]
fn every_dependency_precedes_its_step() {
    for dag in dags(8, 6, 50) {
        for (i, step) in dag.steps.iter().enumerate() {
            assert!(step.deps.iter().all(|&p| p < i), "step {i} depends forwards: {:?}", step.deps);
        }
    }
}

/// Every sample is accounted for exactly once per round, and the terminal
/// step is unique and depended on by nobody.
#[test]
fn a_round_partitions_its_samples_and_only_the_last_step_is_terminal() {
    for dag in dags(8, 6, 50) {
        let terminals: Vec<usize> = (0..dag.steps.len()).filter(|&i| dag.steps[i].terminal).collect();
        assert_eq!(terminals, vec![dag.steps.len() - 1], "terminal set is not the last step alone");
        let last = dag.steps.len() - 1;
        assert!(dag.steps.iter().all(|s| !s.deps.contains(&last)), "something depends on the terminal");
        assert_eq!(dag.steps[last].samples.len(), dag.samples as usize, "the return stage loses samples");
    }
}

/// Convergence and divergence both occur, and divergence is readable from
/// `deps` alone — no stored flag to fall out of sync.
#[test]
fn both_convergence_and_divergence_are_declared() {
    let all = dags(8, 6, 100);
    let converged = all.iter().flat_map(|d| &d.steps).filter(|s| s.samples.len() > 1).count();
    let diverged = all
        .iter()
        .flat_map(|d| d.steps.iter().enumerate().map(move |(i, s)| (d, i, s)))
        .filter(|(d, i, s)| d.steps.iter().skip(i + 1).any(|o| o.deps == s.deps))
        .count();
    assert!(converged > 0, "no step ever holds more than one sample");
    assert!(diverged > 0, "no two steps ever share a dependency");
}

/// The default config (one plate, one round) declares a drawn plan on every event: the drawn
/// walk it used to take instead is gone.
#[test]
fn the_default_config_declares_a_drawn_plan_on_every_event() {
    let events = crate::demand::generate(&Parameters::default(), 42);
    assert!(!events.is_empty());
    for e in &events {
        let d = e.dag.as_ref().expect("every event carries its plan");
        assert!(d.drawn, "a generated plan is drawn");
        assert_eq!((d.samples, d.steps.len()), (1, 4), "retrieve, one round, measure, return");
        assert!(d.steps.iter().all(|s| s.duration > 0.0), "a step without drawn minutes: {:?}", d.steps);
    }
}

/// A non-degenerate config declares one on every event, periodic ones too.
#[test]
fn a_widened_config_declares_one_dag_per_event() {
    let params = Parameters { samples_max: 8, steps_max: 6, periodic_experiments: 2, ..Default::default() };
    let events = crate::demand::generate(&params, 42);
    assert!(events.iter().all(|e| e.dag.is_some()), "some event carries no DAG");
    let d = events[0].dag.as_ref().unwrap();
    assert_eq!(d.samples as usize, events[0].samples, "declared samples disagree with the event");
}

/// The storage class is never a processing step, and a class `class_mix` weights at 0 is never
/// drawn, whatever the facility holds.
#[test]
fn a_step_never_names_storage_or_a_class_weighted_zero() {
    let params = Parameters { class_mix: [1.0, 3.0, 0.0, 0.0], samples_max: 4, steps_max: 6, ..Default::default() };
    let mut rng = rand::rngs::StdRng::seed_from_u64(5);
    for _ in 0..200 {
        let d = draw(4, 6, &params, &mut rng);
        let middle = &d.steps[1..d.steps.len() - 2];
        assert!(middle.iter().all(|s| s.kind != STORAGE_TRAITS && s.kind != crate::graph::DEFAULT_PROCESSING_TYPES[1]), "{middle:?}");
    }
}

/// A discarded plate is never measured.
#[test]
fn a_trashed_plate_is_not_measured() {
    let params = Parameters { trash_probability: 0.5, ..Default::default() };
    let mut rng = rand::rngs::StdRng::seed_from_u64(9);
    let drawn: Vec<ExperimentDag> = (0..100).map(|_| draw(4, 2, &params, &mut rng)).collect();
    assert!(drawn.iter().any(|d| !d.trash.is_empty()), "nothing trashed at probability 0.5");
    assert!(drawn.iter().all(|d| d.measured().iter().all(|p| !d.trash.contains(p))));
}
