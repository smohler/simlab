pub mod counts;
pub mod mix;
pub mod ratios;
pub mod scalars;
pub mod timing;

use simlab::distributions::TimingDistribution;
use simlab::parameters::Parameters;

/// A named simulation parameter that can be set to a scalar value.
/// This drives both `--curves` (a swept value) and `--montecarlo`
/// (a per-replication draw).
pub trait Tunable: Sync {
    fn name(&self) -> &'static str;
    fn describe(&self) -> &'static str;
    fn apply(&self, p: &mut Parameters, value: f64);

    /// Distribution-backed params override this so Monte-Carlo can inject a
    /// real sampling distribution instead of collapsing to a per-rep constant.
    fn as_distributional(&self) -> Option<&dyn Distributional> {
        None
    }

    /// Whether this param is valid as a `--curves`/`--montecarlo` variable.
    /// Axis-defining counts (bpa_num, ipb_num) return false: they set the
    /// instrument-count axis rather than being swept against it.
    fn curve_safe(&self) -> bool {
        true
    }
}

/// A parameter backed by a `TimingDistribution` field, enabling true
/// Monte-Carlo sampling rather than a collapsed constant.
pub trait Distributional {
    fn set_distribution(&self, p: &mut Parameters, dist: TimingDistribution);
}

/// The single source of truth for all tunable parameters.
static REGISTRY: &[&dyn Tunable] = &[
    &counts::Samples,
    &counts::Steps,
    &counts::TotalExperiments,
    &counts::Complexity,
    &counts::StorageCapacity,
    &counts::TpaNum,
    &counts::IptNum,
    &timing::T2tTime,
    &timing::I2iTime,
    &timing::Downtime,
    &timing::TransitFraction,
    &timing::StorageTime,
    &timing::SingleShortTime,
    &timing::SingleLongTime,
    &timing::MultiShortTime,
    &timing::MultiLongTime,
    &scalars::FailRate,
    &scalars::DistBalance,
    &scalars::Burstiness,
    &scalars::Cyclicality,
    &scalars::PeakHour,
    &scalars::OpenHour,
    &scalars::CloseHour,
    &ratios::Storage,
    &ratios::SingleLong,
    &ratios::MultiShort,
    &ratios::MultiLong,
    &ratios::SingleShort,
    &mix::MixSingleLong,
    &mix::MixMultiShort,
    &mix::MixMultiLong,
    &mix::MixSingleShort,
];

pub fn registry() -> &'static [&'static dyn Tunable] {
    REGISTRY
}

/// Look up a tunable parameter by name.
pub fn lookup(name: &str) -> Option<&'static dyn Tunable> {
    registry().iter().copied().find(|t| t.name() == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_finds_known() {
        assert!(lookup("fail_rate").is_some());
        assert!(lookup("single_long_time").is_some());
    }

    #[test]
    fn lookup_finds_demand_curve_params() {
        // The explicit-arrival-rate model: N + curve family are all tunable.
        for name in ["total_experiments", "burstiness", "cyclicality", "peak_hour"] {
            assert!(lookup(name).is_some(), "{name} should be registered");
        }
    }

    #[test]
    fn lookup_rejects_unknown() {
        assert!(lookup("not_a_param").is_none());
    }

    #[test]
    fn burst_size_is_no_longer_tunable() {
        // Deprecated: replaced by total_experiments + curve params.
        assert!(lookup("burst_size").is_none());
    }

    #[test]
    fn names_are_unique() {
        let names: Vec<&str> = registry().iter().map(|t| t.name()).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(names.len(), sorted.len(), "duplicate param name in registry");
    }

    #[test]
    fn axis_params_are_not_curve_safe() {
        assert!(!lookup("bpa_num").unwrap().curve_safe());
        assert!(!lookup("ipb_num").unwrap().curve_safe());
    }

    #[test]
    fn distributional_params_expose_capability() {
        assert!(lookup("samples").unwrap().as_distributional().is_some());
        assert!(lookup("fail_rate").unwrap().as_distributional().is_none());
    }
}
