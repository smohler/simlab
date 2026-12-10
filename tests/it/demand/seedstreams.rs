//! S-92: one rng stream per experiment, and one per RUN that does not overlap its
//! neighbours'.
//!
//! Two properties, both prerequisites for the concurrent walk E3 builds:
//!
//! (a) ORDER INVARIANCE. An experiment's draws are a function of `(seed, experiment_id)`
//!     and nothing else, so interleaving cannot change what any dot does. Without this a
//!     concurrent model is not reproducible at all — the same seed would give a different
//!     answer per scheduling accident.
//! (b) SEED INDEPENDENCE. `exp_seed` used to be `seed.wrapping_add(experiment_id)`, so a
//!     900-experiment run at seed 42 used streams 42..941 and one at seed 17 used 17..916
//!     — 875 of 900 streams SHARED, remapped onto different experiments. Every "N seeds"
//!     claim in the repo was weaker than it read. The measured tell is failure-count
//!     variance far under binomial across seeds, which is what this pins.

use simlab::parameters::Parameters;
use simlab::{demand, engine, graph, scheduler};

/// `DEFAULT_FAIL_RATE`, restated: the draw probability the variance is compared against.
const P_FAIL: f64 = 0.02;

/// Enough seeds for a sample variance to mean anything, few enough to stay a test:
/// 20 runs of the default config is ~0.2 s.
const SEEDS: u64 = 20;

fn failures(seed: u64) -> f64 {
    let p = Parameters::default();
    let g = graph::Graph::build(&p);
    let ev = demand::generate(&p, seed);
    let s = scheduler::from_name(&p.scheduler_type);
    engine::run(&g, &p, &ev, seed, &*s).failures.len() as f64
}

/// Sample variance (n-1), and the mean it is taken about.
fn spread(xs: &[f64]) -> (f64, f64) {
    let n = xs.len() as f64;
    let mean = xs.iter().sum::<f64>() / n;
    let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0);
    (mean, var)
}

/// One failure draw per experiment, so an independent-stream run's failure count is a
/// binomial draw and its variance is about `mean * (1 - p)`. The trial count is not
/// needed: `mean` estimates `n*p`, and at the default config it lands on 900 x 0.02 = 18.
///
/// Measured before the fix, seeds 1..=20 on the default config: **every seed reported 18**,
/// sample variance 0.0000 against a binomial 17.64. Adding the id to the seed made seed
/// `s+1` walk seed `s`'s streams shifted by one experiment, and 98% of experiments never
/// fail, so the count physically could not move. The same code at seeds 1000, 2000, ...
/// 20000 — windows that do not overlap — gave variance 36.47. That pair of numbers is the
/// defect: the variance was a function of seed SPACING, which no independent stream has.
///
/// Lower bound only. Over-dispersion (the spaced-seed run sat at 2.06x binomial) is a
/// clustering question, not this one; collapse toward zero is what shared streams look
/// like and all this test claims.
#[test]
fn failure_counts_vary_across_seeds_like_independent_draws() {
    let counts: Vec<f64> = (1..=SEEDS).map(failures).collect();
    let (mean, var) = spread(&counts);
    let binomial = mean * (1.0 - P_FAIL);
    println!("mean={mean:.4} var={var:.4} binomial={binomial:.4} counts={counts:?}");
    assert!(
        var > 0.5 * binomial,
        "failure count variance {var:.4} against binomial {binomial:.4} (mean {mean:.4}): \
         seeds are not independent draws"
    );
}

/// The same experiment, run FIRST and run LAST, must take the same route through the same
/// failures. Each run is the experiment alone on a fresh facility, so any difference is a stream
/// that outlived a run, which is the whole claim: `(seed, experiment_id)` decides an experiment's
/// failure draws (`engine::core`'s per-experiment `FAIL_SEED_SALT` stream), the order of runs
/// does not. Rebuild slice 5b: through `engine::run`, the old walk's `build_declared` is gone.
#[test]
fn an_experiments_walk_does_not_depend_on_when_it_is_walked() {
    let p = Parameters { fail_rate: 0.3, ..Parameters::default() };
    let g = graph::Graph::build(&p);
    let ev = demand::generate(&p, 42);
    let s = scheduler::from_name(&p.scheduler_type);

    let forward: Vec<Vec<usize>> = (0..6).map(|i| nodes_visited(&g, &p, &ev[i], 42, &*s)).collect();
    let reversed: Vec<Vec<usize>> =
        (0..6).rev().map(|i| nodes_visited(&g, &p, &ev[i], 42, &*s)).collect();

    for (i, want) in forward.iter().enumerate() {
        let got = &reversed[5 - i];
        assert_eq!(got, want, "experiment {i} walked a different route when walked last");
    }
    assert!(forward.iter().any(|v| v.contains(&usize::MAX)), "precondition: some experiment met a failure");
}

/// Every node every dot of one experiment touched, in order, then a `usize::MAX` marker and the
/// node of every failure it met: the run's whole rng-driven shape (node picks, failures,
/// reroutes) in one comparable value.
fn nodes_visited(
    g: &graph::Graph,
    p: &Parameters,
    ev: &demand::DemandEvent,
    seed: u64,
    s: &dyn scheduler::Scheduler,
) -> Vec<usize> {
    let r = engine::run(g, p, std::slice::from_ref(ev), seed, s);
    let path = &r.experiments[0].path;
    let visited = path.dots.iter().flat_map(|d| d.steps.iter().copied());
    let failed = path.failures.iter().map(|f| f.node);
    let marker = (!path.failures.is_empty()).then_some(usize::MAX);
    visited.chain(marker).chain(failed).collect()
}

