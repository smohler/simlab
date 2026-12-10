use crate::moments::mean_from_params;
use crate::sampling::sample_from_params;
use rand::Rng;
use serde::{Deserialize, Serialize};

// The sampling helpers moved to `sim::sampling` (C7), but `sample_gamma_gap` is
// part of this module's established path — `arrivals` imports it from here.
pub use crate::sampling::sample_gamma_gap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DistributionType {
    Constant,
    Normal,
    LogNormal,
    Uniform,
    Exponential,
    Gamma,
    Beta,
}

/// Last stop for every drawn value and every analytic mean.
///
/// A degenerate parameter makes a family return a non-finite number rather than
/// an error: `Exp::new(0.0)` succeeds and samples `+inf`, `Beta { alpha: 0.0,
/// beta: 0.0 }` has mean `0/0`. Left alone that becomes infinite durations, then
/// `0/0 = NaN` aggregate metrics, which `serde_json` writes as `null` — and the
/// web readout died on `null.toFixed(1)`, taking the render loop with it.
///
/// Guarded here, at the two choke points (`sample_from_params`,
/// `mean_from_params`), so no caller has to know which of the seven variants can
/// degenerate. `TimingDistribution::sample` still applies its own 0.1 floor on
/// top, so a degenerate duration reads as "minimum", never as "forever".
pub(crate) fn finite_or_zero(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DistributionParams {
    Constant { value: f64 },
    Normal { mean: f64, std_dev: f64 },
    LogNormal { mu: f64, sigma: f64 },
    Beta { alpha: f64, beta: f64, min: f64, max: f64 },
    Uniform { min: f64, max: f64 },
    Exponential { lambda: f64 },
    Gamma { shape: f64, scale: f64 },
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum TimingDistribution {
    Full {
        #[serde(rename = "type")]
        dist_type: DistributionType,
        params: DistributionParams,
    },
    Simple(f64),
}

impl<'de> Deserialize<'de> for TimingDistribution {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        if let Some(num) = value.as_f64() {
            return Ok(TimingDistribution::Simple(num));
        }
        parse_full_distribution(value)
    }
}

fn parse_full_distribution<E: serde::de::Error>(
    value: serde_json::Value,
) -> Result<TimingDistribution, E> {
    #[derive(Deserialize)]
    struct FullDist {
        #[serde(rename = "type")]
        dist_type: DistributionType,
        params: DistributionParams,
    }

    serde_json::from_value::<FullDist>(value)
        .map(|d| TimingDistribution::Full {
            dist_type: d.dist_type,
            params: d.params,
        })
        .map_err(E::custom)
}

impl TimingDistribution {
    pub fn constant(value: f64) -> Self {
        TimingDistribution::Full {
            dist_type: DistributionType::Constant,
            params: DistributionParams::Constant { value },
        }
    }

    /// Sample a duration/count value, clamped to a minimum of 0.1 (durations and
    /// counts can never be zero). NOT valid for probability/fraction parameters
    /// like fail_rate — use `sample_raw` for those.
    pub fn sample(&self, rng: &mut impl Rng) -> f64 {
        self.sample_raw(rng).max(0.1)
    }

    /// Sample the raw distribution with no floor. Callers that model
    /// probabilities/fractions (0..1) must apply their own bounds.
    pub fn sample_raw(&self, rng: &mut impl Rng) -> f64 {
        match self {
            TimingDistribution::Simple(val) => *val,
            TimingDistribution::Full { params, .. } => sample_from_params(params, rng),
        }
    }

    /// The same value on every draw, and no draw from the rng: a bare number or a `Constant`.
    pub fn is_constant(&self) -> bool {
        matches!(self, TimingDistribution::Simple(_) | TimingDistribution::Full { params: DistributionParams::Constant { .. }, .. })
    }

    pub fn mean(&self) -> f64 {
        match self {
            TimingDistribution::Simple(val) => *val,
            TimingDistribution::Full { params, .. } => mean_from_params(params),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialize_distribution() {
        let dist = TimingDistribution::constant(5.0);
        let json = serde_json::to_string(&dist).unwrap();
        assert!(json.contains("constant"));
    }

    #[test]
    fn deserialize_distribution() {
        let json = r#"{"type":"normal","params":{"mean":10.0,"std_dev":2.0}}"#;
        let dist: TimingDistribution = serde_json::from_str(json).unwrap();
        assert_eq!(dist.mean(), 10.0);
    }

    // === CRITICAL REGRESSION TESTS ===
    // These tests prevent the Beta→Uniform deserialization bug from returning

    #[test]
    fn beta_deserialization_from_json() {
        let json = r#"{"type": "beta", "params": {"alpha": 2.0, "beta": 5.0, "min": 1.0, "max": 8.0}}"#;
        let dist: TimingDistribution = serde_json::from_str(json)
            .expect("Failed to deserialize Beta distribution");

        // Verify it's actually Beta, not accidentally Uniform
        match dist {
            TimingDistribution::Full { dist_type: DistributionType::Beta, ref params } => {
                match params {
                    DistributionParams::Beta { alpha, beta, min, max } => {
                        assert_eq!(*alpha, 2.0);
                        assert_eq!(*beta, 5.0);
                        assert_eq!(*min, 1.0);
                        assert_eq!(*max, 8.0);
                    }
                    _ => panic!("Expected Beta params, got {:?}", params),
                }
            }
            _ => panic!("Expected Beta distribution, got {:?}", dist),
        }

        // Verify mean is correct for Beta(2,5) on [1,8]
        // mean = 1 + (2/7) * 7 = 3.0
        let mean = dist.mean();
        assert!((mean - 3.0).abs() < 0.01, "Beta(2,5) mean should be ~3.0, got {}", mean);
    }

    #[test]
    fn uniform_vs_beta_are_different() {
        // This test ensures Beta doesn't accidentally get parsed as Uniform
        let beta_json = r#"{"type": "beta", "params": {"alpha": 1.0, "beta": 9.0, "min": 1.0, "max": 8.0}}"#;
        let uniform_json = r#"{"type": "uniform", "params": {"min": 1.0, "max": 8.0}}"#;

        let beta: TimingDistribution = serde_json::from_str(beta_json).unwrap();
        let uniform: TimingDistribution = serde_json::from_str(uniform_json).unwrap();

        let beta_mean = beta.mean();
        let uniform_mean = uniform.mean();

        // Beta(1,9) mean = 1.7, Uniform mean = 4.5
        assert!((beta_mean - 1.7).abs() < 0.1, "Beta mean should be ~1.7, got {}", beta_mean);
        assert!((uniform_mean - 4.5).abs() < 0.1, "Uniform mean should be ~4.5, got {}", uniform_mean);
        assert!((beta_mean - uniform_mean).abs() > 2.0,
            "Beta and Uniform should differ by >2.0, got {} vs {}", beta_mean, uniform_mean);
    }

    #[test]
    fn all_distribution_types_deserialize_correctly() {
        let cases = vec![
            (r#"{"type": "constant", "params": {"value": 5.0}}"#, DistributionType::Constant),
            (r#"{"type": "normal", "params": {"mean": 5.0, "std_dev": 1.0}}"#, DistributionType::Normal),
            (r#"{"type": "lognormal", "params": {"mu": 1.6, "sigma": 0.2}}"#, DistributionType::LogNormal),
            (r#"{"type": "uniform", "params": {"min": 1.0, "max": 8.0}}"#, DistributionType::Uniform),
            (r#"{"type": "exponential", "params": {"lambda": 0.2}}"#, DistributionType::Exponential),
            (r#"{"type": "gamma", "params": {"shape": 2.0, "scale": 2.5}}"#, DistributionType::Gamma),
            (r#"{"type": "beta", "params": {"alpha": 2.0, "beta": 5.0, "min": 1.0, "max": 8.0}}"#, DistributionType::Beta),
        ];

        for (json, expected_type) in cases {
            let dist: TimingDistribution = serde_json::from_str(json)
                .unwrap_or_else(|e| panic!("Failed to deserialize {}: {}", json, e));

            match dist {
                TimingDistribution::Full { dist_type, .. } => {
                    assert_eq!(
                        std::mem::discriminant(&dist_type),
                        std::mem::discriminant(&expected_type),
                        "Expected {:?}, got {:?} for JSON: {}",
                        expected_type, dist_type, json
                    );
                }
                _ => panic!("Expected Full distribution, got Simple for: {}", json),
            }
        }
    }
}
