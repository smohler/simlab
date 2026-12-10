//! The analytic mean of a `DistributionParams` — no rng involved. Tiered the same
//! way as sampling (`simple` -> `continuous` -> `stochastic`) so each function
//! matches only the variants it owns.
//!
//! Extracted from `distributions.rs` (C7): that file was 401 LOC against the 250
//! limit. Tests are inline because `sim/` is at the 5-subfolder limit, so a
//! `moments/` directory is unavailable.

use crate::distributions::{DistributionParams, finite_or_zero};

fn mean_simple(params: &DistributionParams) -> Option<f64> {
    match params {
        DistributionParams::Constant { value } => Some(*value),
        DistributionParams::Normal { mean, .. } => Some(*mean),
        _ => None,
    }
}

fn mean_continuous(params: &DistributionParams) -> Option<f64> {
    match params {
        DistributionParams::LogNormal { mu, sigma } => Some((mu + sigma.powi(2) / 2.0).exp()),
        DistributionParams::Uniform { min, max } => Some((min + max) / 2.0),
        DistributionParams::Beta { alpha, beta, min, max } => {
            let mean_01 = alpha / (alpha + beta);
            Some(min + mean_01 * (max - min))
        }
        _ => None,
    }
}

fn mean_stochastic(params: &DistributionParams) -> f64 {
    match params {
        DistributionParams::Exponential { lambda } => 1.0 / lambda,
        DistributionParams::Gamma { shape, scale } => shape * scale,
        _ => 0.0,
    }
}

pub(crate) fn mean_from_params(params: &DistributionParams) -> f64 {
    finite_or_zero(
        mean_simple(params)
            .or_else(|| mean_continuous(params))
            .unwrap_or_else(|| mean_stochastic(params)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::distributions::{DistributionType, TimingDistribution};

    fn full(dist_type: DistributionType, params: DistributionParams) -> TimingDistribution {
        TimingDistribution::Full { dist_type, params }
    }

    #[test]
    fn beta_mean_calculation() {
        let low_skew = full(
            DistributionType::Beta,
            DistributionParams::Beta { alpha: 1.0, beta: 9.0, min: 1.0, max: 8.0 },
        );

        let high_skew = full(
            DistributionType::Beta,
            DistributionParams::Beta { alpha: 9.0, beta: 1.0, min: 1.0, max: 8.0 },
        );

        let low_mean = low_skew.mean();
        let high_mean = high_skew.mean();

        // Beta(1,9): mean = 1 + (1/10) * 7 = 1.7
        // Beta(9,1): mean = 1 + (9/10) * 7 = 7.3
        assert!((low_mean - 1.7).abs() < 0.01, "Beta(1,9) mean should be ~1.7, got {}", low_mean);
        assert!((high_mean - 7.3).abs() < 0.01, "Beta(9,1) mean should be ~7.3, got {}", high_mean);
    }

    /// Each closed form, checked against the value computed by hand. The moved
    /// tests only ever asserted the Constant, Normal, Uniform, and Beta means.
    #[test]
    fn each_family_reports_its_closed_form_mean() {
        let cases = [
            (DistributionParams::Constant { value: 5.0 }, 5.0),
            (DistributionParams::Normal { mean: 10.0, std_dev: 2.0 }, 10.0),
            (DistributionParams::Uniform { min: 1.0, max: 8.0 }, 4.5),
            (DistributionParams::Exponential { lambda: 0.2 }, 5.0),
            (DistributionParams::Gamma { shape: 2.0, scale: 2.5 }, 5.0),
        ];
        for (params, want) in &cases {
            let got = mean_from_params(params);
            assert!((got - want).abs() < 1e-9, "{params:?}: got {got}, want {want}");
        }
    }

    /// LogNormal's mean is `exp(mu + sigma^2/2)`, NOT `exp(mu)` — the sigma term is
    /// easy to drop and nothing else would catch it.
    #[test]
    fn the_lognormal_mean_includes_the_sigma_correction() {
        let params = DistributionParams::LogNormal { mu: 1.6, sigma: 0.5 };
        let got = mean_from_params(&params);
        let want = (1.6 + 0.25 / 2.0_f64).exp();
        assert!((got - want).abs() < 1e-9, "got {got}, want {want}");
        assert!(got > 1.6_f64.exp(), "sigma correction must raise the mean");
    }

    /// The mean is scale-invariant in the sense that widening a uniform range
    /// symmetrically leaves the midpoint alone.
    #[test]
    fn a_symmetric_widening_leaves_the_uniform_mean_fixed() {
        let narrow = mean_from_params(&DistributionParams::Uniform { min: 4.0, max: 6.0 });
        let wide = mean_from_params(&DistributionParams::Uniform { min: 1.0, max: 9.0 });
        assert!((narrow - wide).abs() < 1e-9, "{narrow} vs {wide}");
    }

    /// A symmetric Beta sits at the midpoint of its own range, which is what makes
    /// the alpha/beta skew visible as a departure from it.
    #[test]
    fn a_symmetric_beta_sits_at_its_range_midpoint() {
        let params = DistributionParams::Beta { alpha: 3.0, beta: 3.0, min: 2.0, max: 10.0 };
        assert!((mean_from_params(&params) - 6.0).abs() < 1e-9);
    }
}
