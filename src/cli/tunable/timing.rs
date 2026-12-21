use super::{Distributional, Tunable};
use simlab::distributions::TimingDistribution;
use simlab::parameters::Parameters;

pub struct T2tTime;
impl Tunable for T2tTime {
    fn name(&self) -> &'static str { "b2b_time" }
    fn describe(&self) -> &'static str { "bench-to-bench transit time (min)" }
    fn apply(&self, p: &mut Parameters, value: f64) { p.b2b_time = value; }
}

pub struct I2iTime;
impl Tunable for I2iTime {
    fn name(&self) -> &'static str { "i2i_time" }
    fn describe(&self) -> &'static str { "instrument-to-instrument transit time (min)" }
    fn apply(&self, p: &mut Parameters, value: f64) { p.i2i_time = value; }
}

pub struct Downtime;
impl Tunable for Downtime {
    fn name(&self) -> &'static str { "downtime" }
    fn describe(&self) -> &'static str { "instrument recovery duration (min)" }
    fn apply(&self, p: &mut Parameters, value: f64) { p.downtime = value; }
}

/// The transport/processing SPLIT, held at a fixed time budget. Unlike
/// `b2b_time`, sweeping this does not change total configured time — so a curve
/// over it isolates the ratio from the magnitude.
pub struct TransitFraction;
impl Tunable for TransitFraction {
    fn name(&self) -> &'static str { "transit_fraction" }
    fn describe(&self) -> &'static str { "transport share T/(T+P), fixed time budget" }
    fn apply(&self, p: &mut Parameters, value: f64) { p.set_transit_fraction(value); }
}

/// A node-execution timing param backed by a `TimingDistribution` field.
macro_rules! node_time {
    ($ty:ident, $field:ident, $name:literal, $desc:literal) => {
        pub struct $ty;
        impl Tunable for $ty {
            fn name(&self) -> &'static str { $name }
            fn describe(&self) -> &'static str { $desc }
            fn apply(&self, p: &mut Parameters, value: f64) {
                p.$field = TimingDistribution::constant(value);
            }
            fn as_distributional(&self) -> Option<&dyn Distributional> { Some(&$ty) }
        }
        impl Distributional for $ty {
            fn set_distribution(&self, p: &mut Parameters, dist: TimingDistribution) {
                p.$field = dist;
            }
        }
    };
}

node_time!(StorageTime, storage_time, "storage_time", "Storage retrieval and return time (min)");
node_time!(SingleShortTime, single_short_time, "single_short_time", "Single/Short node execution time (min)");
node_time!(SingleLongTime, single_long_time, "single_long_time", "Single/Long node execution time (min)");
node_time!(MultiShortTime, multi_short_time, "multi_short_time", "Multi/Short node execution time (min)");
node_time!(MultiLongTime, multi_long_time, "multi_long_time", "Multi/Long node execution time (min)");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b2b_sets_field() {
        let mut p = Parameters::default();
        T2tTime.apply(&mut p, 10.0);
        assert_eq!(p.b2b_time, 10.0);
    }

    #[test]
    fn node_time_apply_sets_constant() {
        let mut p = Parameters::default();
        SingleLongTime.apply(&mut p, 30.0);
        assert_eq!(p.single_long_time.mean(), 30.0);
    }

    #[test]
    fn node_time_is_distributional() {
        assert!(SingleLongTime.as_distributional().is_some());
    }

    #[test]
    fn node_time_set_distribution() {
        let mut p = Parameters::default();
        let d = SingleShortTime.as_distributional().unwrap();
        d.set_distribution(&mut p, TimingDistribution::constant(7.0));
        assert_eq!(p.single_short_time.mean(), 7.0);
        assert_eq!(p.storage_time.mean(), Parameters::default().storage_time.mean(), "storage keeps its own time");
    }
}
