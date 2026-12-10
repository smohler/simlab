//! `samples_max` / `steps_max` must actually widen the workload.
//!
//! Two controls describe one draw: the `[min, max]` range and the optional
//! `*_distribution`. Precedence is now explicit — no distribution means the range
//! IS the instruction (uniform across it); a distribution shapes the draw and the
//! range only clamps.
//!
//! This used to be a bug pin. `*_distribution` defaulted to `constant(1)`, and
//! `sample_complexity` clamped that draw into `[min, max]`, so a constant 1 always
//! landed on `min`: `steps_min: 2, steps_max: 16` produced a flat 2, `*_max` was
//! inert, and every sweep that varied it measured nothing.

use simlab::parameters::Parameters;
use simlab::{demand, distributions as d};

fn uniform(min: f64, max: f64) -> d::TimingDistribution {
    d::TimingDistribution::Full {
        dist_type: d::DistributionType::Uniform,
        params: d::DistributionParams::Uniform { min, max },
    }
}

/// (min observed, max observed, mean) of the `steps` field over 2000 arrivals.
fn spread(steps_min: usize, steps_max: usize, dist: Option<d::TimingDistribution>) -> (usize, usize, f64) {
    let p = Parameters {
        total_experiments: 2000,
        steps_min,
        steps_max,
        steps_distribution: dist,
        ..Parameters::default()
    };
    let ev = demand::generate(&p, 4);
    let lo = ev.iter().map(|e| e.steps).min().unwrap_or(0);
    let hi = ev.iter().map(|e| e.steps).max().unwrap_or(0);
    let mean = ev.iter().map(|e| e.steps as f64).sum::<f64>() / ev.len() as f64;
    (lo, hi, mean)
}

#[test]
fn a_bare_range_is_sampled_across_its_whole_width() {
    let (lo, hi, mean) = spread(2, 16, None);
    println!("steps 2..16, no distribution: observed {lo}..{hi}, mean {mean:.2}");
    assert_eq!((lo, hi), (2, 16), "a bare range must reach both ends");
    assert!((mean - 9.0).abs() < 0.5, "uniform 2..16 mean should be ~9.0, got {mean:.2}");
}

#[test]
fn a_distribution_shapes_the_draw_and_the_range_only_clamps() {
    // Skewed low: most draws land near 2 even though the range reaches 16.
    let (lo, hi, mean) = spread(
        2,
        16,
        Some(d::TimingDistribution::Full {
            dist_type: d::DistributionType::Beta,
            params: d::DistributionParams::Beta { alpha: 1.0, beta: 9.0, min: 2.0, max: 16.0 },
        }),
    );
    println!("steps 2..16, Beta(1,9): observed {lo}..{hi}, mean {mean:.2}");
    assert!(mean < 6.0, "a low-skewed distribution must pull the mean down, got {mean:.2}");

    // A constant pins the count regardless of how wide the range is.
    let (clo, chi, _) = spread(2, 16, Some(d::TimingDistribution::constant(7.0)));
    assert_eq!((clo, chi), (7, 7), "a constant distribution must pin the count");

    // Draws outside the range are clamped, not rejected.
    let (ulo, uhi, _) = spread(4, 6, Some(uniform(1.0, 20.0)));
    assert_eq!((ulo, uhi), (4, 6), "the range must clamp an over-wide distribution");
}
