//! Drawing a value from a `DistributionParams`. One helper per family, dispatched
//! by `sample_from_params` through three `Option`-returning tiers so no single
//! function has to match all seven variants.
//!
//! Extracted from `distributions.rs` (C7): that file was 401 LOC against the 250
//! limit. Tests are inline because `sim/` is at the 5-subfolder limit, so a
//! `sampling/` directory is unavailable.

use crate::distributions::{DistributionParams, finite_or_zero};
use rand::Rng;
use rand_distr::{Beta, Distribution, Exp, Gamma, LogNormal, Normal, Uniform};

/// Sample a positive inter-arrival gap from Gamma(shape, scale).
/// Used by demand generation to tune arrival burstiness (CV = 1/sqrt(shape)).
pub fn sample_gamma_gap(shape: f64, scale: f64, rng: &mut impl Rng) -> f64 {
    sample_gamma(shape, scale, rng).max(1e-6)
}

fn sample_exponential(lambda: f64, rng: &mut impl Rng) -> f64 {
    Exp::new(lambda)
        .unwrap_or(Exp::new(1.0).unwrap())
        .sample(rng)
}

fn sample_gamma(shape: f64, scale: f64, rng: &mut impl Rng) -> f64 {
    Gamma::new(shape, scale)
        .unwrap_or(Gamma::new(2.0, 1.0).unwrap())
        .sample(rng)
}

fn sample_normal(mean: f64, std_dev: f64, rng: &mut impl Rng) -> f64 {
    Normal::new(mean, std_dev)
        .unwrap_or(Normal::new(mean, 1.0).unwrap())
        .sample(rng)
}

fn sample_lognormal(mu: f64, sigma: f64, rng: &mut impl Rng) -> f64 {
    LogNormal::new(mu, sigma)
        .unwrap_or(LogNormal::new(mu, 0.1).unwrap())
        .sample(rng)
}

fn sample_uniform(min: f64, max: f64, rng: &mut impl Rng) -> f64 {
    if min < max {
        Uniform::new(min, max).sample(rng)
    } else {
        min
    }
}

fn sample_beta(alpha: f64, beta: f64, min: f64, max: f64, rng: &mut impl Rng) -> f64 {
    let u = Beta::new(alpha, beta)
        .unwrap_or(Beta::new(1.0, 1.0).unwrap())
        .sample(rng);
    min + u * (max - min)
}

fn sample_simple(params: &DistributionParams, rng: &mut impl Rng) -> Option<f64> {
    match params {
        DistributionParams::Constant { value } => Some(*value),
        DistributionParams::Normal { mean, std_dev } => Some(sample_normal(*mean, *std_dev, rng)),
        _ => None,
    }
}

fn sample_continuous(params: &DistributionParams, rng: &mut impl Rng) -> Option<f64> {
    match params {
        DistributionParams::LogNormal { mu, sigma } => Some(sample_lognormal(*mu, *sigma, rng)),
        DistributionParams::Uniform { min, max } => Some(sample_uniform(*min, *max, rng)),
        DistributionParams::Beta { alpha, beta, min, max } => Some(sample_beta(*alpha, *beta, *min, *max, rng)),
        _ => None,
    }
}

fn sample_stochastic(params: &DistributionParams, rng: &mut impl Rng) -> f64 {
    match params {
        DistributionParams::Exponential { lambda } => sample_exponential(*lambda, rng),
        DistributionParams::Gamma { shape, scale } => sample_gamma(*shape, *scale, rng),
        _ => 0.0,
    }
}

pub(crate) fn sample_from_params(params: &DistributionParams, rng: &mut impl Rng) -> f64 {
    let drawn = sample_simple(params, rng)
        .or_else(|| sample_continuous(params, rng))
        .unwrap_or_else(|| sample_stochastic(params, rng));
    finite_or_zero(drawn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::distributions::{DistributionType, TimingDistribution};
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    fn rng() -> StdRng {
        StdRng::seed_from_u64(42)
    }

    fn full(dist_type: DistributionType, params: DistributionParams) -> TimingDistribution {
        TimingDistribution::Full { dist_type, params }
    }

    #[test]
    fn constant_always_same() {
        let dist = TimingDistribution::constant(5.0);
        let mut rng = rng();
        assert_eq!(dist.sample(&mut rng), 5.0);
        assert_eq!(dist.sample(&mut rng), 5.0);
        assert_eq!(dist.mean(), 5.0);
    }

    #[test]
    fn normal_is_deterministic() {
        let dist = full(
            DistributionType::Normal,
            DistributionParams::Normal { mean: 10.0, std_dev: 2.0 },
        );
        let mut rng1 = rng();
        let mut rng2 = rng();
        assert_eq!(dist.sample(&mut rng1), dist.sample(&mut rng2));
        assert_eq!(dist.mean(), 10.0);
    }

    #[test]
    fn samples_are_clamped() {
        let dist = full(
            DistributionType::Normal,
            DistributionParams::Normal { mean: 0.05, std_dev: 1.0 },
        );
        let mut rng = rng();
        for _ in 0..100 {
            let s = dist.sample(&mut rng);
            assert!(s >= 0.1, "sample {} below minimum", s);
        }
    }

    #[test]
    fn beta_distribution_produces_different_values() {
        let mut rng = rng();

        let low_skew = full(
            DistributionType::Beta,
            DistributionParams::Beta { alpha: 1.0, beta: 9.0, min: 1.0, max: 8.0 },
        );

        let high_skew = full(
            DistributionType::Beta,
            DistributionParams::Beta { alpha: 9.0, beta: 1.0, min: 1.0, max: 8.0 },
        );

        // Sample 100 values from each
        let low_samples: Vec<f64> = (0..100).map(|_| low_skew.sample(&mut rng)).collect();
        let high_samples: Vec<f64> = (0..100).map(|_| high_skew.sample(&mut rng)).collect();

        let low_mean = low_samples.iter().sum::<f64>() / 100.0;
        let high_mean = high_samples.iter().sum::<f64>() / 100.0;

        // Beta(1,9) should have mean ~1.7, Beta(9,1) should have mean ~7.3
        assert!(low_mean < 3.0, "Beta(1,9) mean should be < 3.0, got {}", low_mean);
        assert!(high_mean > 6.0, "Beta(9,1) mean should be > 6.0, got {}", high_mean);
        assert!((high_mean - low_mean).abs() > 3.0,
            "Distributions should differ by >3.0, got {} vs {}", low_mean, high_mean);
    }

    /// `sample_raw` has NO floor — that is the whole reason it exists, so that
    /// probability/fraction params like `fail_rate` are not clamped up to 0.1 the
    /// way `sample` clamps durations.
    #[test]
    fn sample_raw_does_not_apply_the_duration_floor() {
        let dist = full(
            DistributionType::Constant,
            DistributionParams::Constant { value: 0.01 },
        );
        let mut rng = rng();
        assert_eq!(dist.sample_raw(&mut rng), 0.01, "raw must pass through");
        assert_eq!(dist.sample(&mut rng), 0.1, "sample floors at 0.1");
    }

    /// A `Simple` distribution short-circuits both paths: it is its own value.
    #[test]
    fn a_simple_distribution_samples_its_own_value() {
        let dist = TimingDistribution::Simple(7.5);
        let mut rng = rng();
        assert_eq!(dist.sample_raw(&mut rng), 7.5);
        assert_eq!(dist.mean(), 7.5);
    }

    /// An inverted uniform range cannot draw, so it degenerates to `min` rather
    /// than panicking inside `Uniform::new`.
    #[test]
    fn an_inverted_uniform_range_returns_its_minimum() {
        let dist = full(
            DistributionType::Uniform,
            DistributionParams::Uniform { min: 6.0, max: 2.0 },
        );
        let mut rng = rng();
        assert_eq!(dist.sample_raw(&mut rng), 6.0);
    }

    /// Gamma gaps are strictly positive: the sampler floors at 1e-6 so a zero gap
    /// can never stall the arrival placement.
    #[test]
    fn a_gamma_gap_is_always_positive() {
        let mut rng = rng();
        for _ in 0..200 {
            let gap = sample_gamma_gap(0.05, 1.0, &mut rng);
            assert!(gap >= 1e-6, "gap {gap} not positive");
        }
    }

    /// Every one of the seven variants draws through `sample_from_params` without
    /// falling to the `0.0` catch-all in `sample_stochastic`.
    #[test]
    fn every_variant_draws_a_nonzero_value() {
        let cases = [
            DistributionParams::Constant { value: 3.0 },
            DistributionParams::Normal { mean: 9.0, std_dev: 0.5 },
            DistributionParams::LogNormal { mu: 1.6, sigma: 0.2 },
            DistributionParams::Uniform { min: 2.0, max: 8.0 },
            DistributionParams::Exponential { lambda: 0.2 },
            DistributionParams::Gamma { shape: 2.0, scale: 2.5 },
            DistributionParams::Beta { alpha: 2.0, beta: 5.0, min: 1.0, max: 8.0 },
        ];
        let mut rng = rng();
        for params in &cases {
            let drawn = sample_from_params(params, &mut rng);
            assert!(drawn > 0.0, "{params:?} drew {drawn}");
        }
    }
}
