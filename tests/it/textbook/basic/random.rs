//! random (today `greedy`, to be renamed `random`, Q9): random routing. Source:
//! Harchol-Balter, Performance Modeling and Design of Computer Systems (2013), ch. 24,
//! "Random" task assignment: each job goes to a server drawn at random, and job sizes are
//! independent of the routing.
//!
//! The rule is addressed as `"random"`. Today `scheduler::from_name` has no such name and
//! silently falls back to `greedy`, the rule these tests are about.
//!
//! Not written: "random spreads load evenly" (200 one-step jobs on two incubators split
//! 100 +/- 30). That already holds today (Inc1 got 103, 101, 95 and 107 of 200 at seeds
//! 1, 2, 3 and 42), so it cannot fail and does not belong in this suite.

use crate::harness::{chain, file, run_with, Run};

const RULE: &str = "random";

/// One Store and one incubator whose own time is DRAWN: the duration of an undeclared
/// step is the workload's draw, so it shows whether the routing draws touch the workload.
const DRAWN: &str = r#"
[lab]
name = "drawn"
[transit]
within_bench = 0.0
between_benches = 0.0
[[bench]]
name = "A"
instruments = [
  { name = "Store", capacity = "single", duration = "short", processing_time = 1.0 },
  { name = "Inc",   capacity = "single", duration = "long",  processing_time = { distribution = "uniform", min = 20.0, max = 60.0 } },
  { name = "Bin", capacity = "trash" },
]
"#;

/// Each experiment's sequence of Inc visit durations, in time order.
fn durations(r: &Run, experiments: usize) -> Vec<Vec<f64>> {
    (0..experiments).map(|e| r.of(e).iter().filter(|v| v.instrument.as_deref() == Some("Inc")).map(|v| v.end - v.start).collect()).collect()
}

/// **Property (Harchol-Balter 2013 ch. 24; Q9):** random routing picks among eligible
/// instruments with its own rng and never changes the workload. The set of steps and
/// their durations is the same whichever rule routes them.
///
/// **Scenario:** [`DRAWN`] (one Store, one Inc whose time is uniform(20, 60)). Four
/// experiments at 0, 1, 2, 3, each with two undeclared incubate steps, plus their
/// measurement on Inc. With one instrument per class there is nothing to route, so every
/// rule walks the same instruments. The lab is deliberately not constant: a drawn time is
/// the only place a shared rng becomes visible. The assertion compares two runs; it
/// records no value.
///
/// **By hand:** each experiment's three Inc durations under `random` equal those under
/// `fcfs` (the deterministic reference) at the same seed, for seeds 1-5. The
/// probability of a chance match is zero.
///
/// **Today:** `greedy`'s `choose` draws from the experiment's walk rng even for a
/// one-element list, which shifts every later draw. At seed 42 E0's second incubation is
/// 37.5 min under greedy and 28.2 under fcfs (audit S8: the class mix moves the same way
/// on generated demand).
///
/// **Assumes:** Q9 (its own rng). Durations are drawn per experiment, so contention cannot
/// reorder them.
#[test]
fn random_routing_never_changes_the_workload() {
    let experiments = file((0..4).map(|i| chain(f64::from(i), &[("incubate", 0.0), ("incubate", 0.0)])).collect());
    for seed in 1..=5 {
        let rand = run_with(RULE, DRAWN, &experiments, seed, |_, _| {});
        let fcfs = run_with("fcfs", DRAWN, &experiments, seed, |_, _| {});
        for e in 0..4 {
            assert_eq!(rand.path(e), fcfs.path(e), "precondition (seed {seed}): E{e} walks the same instruments");
            assert!({ let p = rand.path(e); p.first().map(String::as_str) == Some("Store") && p.last().map(String::as_str) == Some("Store") && p.iter().filter(|n| *n == "Inc").count() == 3 && p.iter().all(|n| n == "Store" || n == "Inc") }, "precondition (seed {seed}): E{e} retrieves, incubates twice, measures, returns (any other visit is a Q3 park at Store)");
        }
        assert_eq!(durations(&rand, 4), durations(&fcfs, 4), "random routing (seed {seed}): the workload's durations do not depend on the rule");
    }
}
