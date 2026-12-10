use super::{Distributional, Tunable};
use simlab::distributions::TimingDistribution;
use simlab::parameters::Parameters;

pub struct TotalExperiments;
impl Tunable for TotalExperiments {
    fn name(&self) -> &'static str { "total_experiments" }
    fn describe(&self) -> &'static str { "total experiments over the window (arrival-curve area N)" }
    fn apply(&self, p: &mut Parameters, value: f64) { p.total_experiments = value as usize; }
}

pub struct StorageCapacity;
impl Tunable for StorageCapacity {
    fn name(&self) -> &'static str { "storage_capacity" }
    fn describe(&self) -> &'static str { "plates per storage node" }
    fn apply(&self, p: &mut Parameters, value: f64) { p.storage_capacity = value as usize; }
}

pub struct TpaNum;
impl Tunable for TpaNum {
    fn name(&self) -> &'static str { "bpa_num" }
    fn describe(&self) -> &'static str { "number of benches (axis-defining)" }
    fn apply(&self, p: &mut Parameters, value: f64) { p.bpa_num = value as usize; }
    fn curve_safe(&self) -> bool { false }
}

pub struct IptNum;
impl Tunable for IptNum {
    fn name(&self) -> &'static str { "ipb_num" }
    fn describe(&self) -> &'static str { "instruments per bench (axis-defining)" }
    fn apply(&self, p: &mut Parameters, value: f64) { p.ipb_num = value as usize; }
    fn curve_safe(&self) -> bool { false }
}

pub struct Complexity;
impl Tunable for Complexity {
    fn name(&self) -> &'static str { "complexity" }
    fn describe(&self) -> &'static str { "combined target visits (sets samples & steps)" }
    fn apply(&self, p: &mut Parameters, value: f64) {
        let target = (value as usize).max(1);
        let sqrt = (target as f64).sqrt().ceil() as usize;
        p.samples = sqrt;
        p.steps = target.div_ceil(sqrt);
    }
}

pub struct Samples;
impl Tunable for Samples {
    fn name(&self) -> &'static str { "samples" }
    fn describe(&self) -> &'static str { "plates/reagents per experiment" }
    fn apply(&self, p: &mut Parameters, value: f64) {
        apply_count_constant(&mut p.samples_distribution, &mut p.samples_min, &mut p.samples_max, value);
    }
    fn as_distributional(&self) -> Option<&dyn Distributional> { Some(&Samples) }
}
impl Distributional for Samples {
    fn set_distribution(&self, p: &mut Parameters, dist: TimingDistribution) {
        widen_count_range(&mut p.samples_min, &mut p.samples_max);
        p.samples_distribution = Some(dist);
    }
}

pub struct Steps;
impl Tunable for Steps {
    fn name(&self) -> &'static str { "steps" }
    fn describe(&self) -> &'static str { "processing steps per experiment" }
    fn apply(&self, p: &mut Parameters, value: f64) {
        apply_count_constant(&mut p.steps_distribution, &mut p.steps_min, &mut p.steps_max, value);
    }
    fn as_distributional(&self) -> Option<&dyn Distributional> { Some(&Steps) }
}
impl Distributional for Steps {
    fn set_distribution(&self, p: &mut Parameters, dist: TimingDistribution) {
        widen_count_range(&mut p.steps_min, &mut p.steps_max);
        p.steps_distribution = Some(dist);
    }
}

/// Pin a count to a constant: min==max makes demand generation return it flatly.
fn apply_count_constant(dist: &mut Option<TimingDistribution>, min: &mut usize, max: &mut usize, value: f64) {
    *dist = None;
    let v = value as usize;
    *min = v;
    *max = v;
}

/// Widen a count range so the injected distribution is what shapes the draw
/// (`sample_complexity` short-circuits to `min` when `min >= max`, and the range
/// only clamps once a distribution is present).
fn widen_count_range(min: &mut usize, max: &mut usize) {
    *min = 1;
    *max = COUNT_CLAMP_MAX;
}

/// Upper clamp for a Monte-Carlo-injected count distribution. Wide enough not to
/// truncate any realistic draw, finite so a heavy tail cannot allocate absurdly.
const COUNT_CLAMP_MAX: usize = 1_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_apply_pins_range() {
        let mut p = Parameters::default();
        Samples.apply(&mut p, 4.0);
        assert_eq!(p.samples_min, 4);
        assert_eq!(p.samples_max, 4);
        assert!(p.samples_distribution.is_none(), "a pinned count needs no distribution");
    }

    #[test]
    fn samples_set_distribution_widens_range() {
        let mut p = Parameters::default();
        let d = Samples.as_distributional().unwrap();
        d.set_distribution(&mut p, TimingDistribution::constant(3.0));
        assert!(p.samples_min < p.samples_max, "range must be open for sampling");
    }

    #[test]
    fn complexity_sets_both() {
        let mut p = Parameters::default();
        Complexity.apply(&mut p, 9.0);
        assert_eq!(p.samples, 3);
        assert_eq!(p.steps, 3);
    }

    #[test]
    fn bpa_num_not_curve_safe() {
        assert!(!TpaNum.curve_safe());
    }

    #[test]
    fn total_experiments_sets_field_and_is_curve_safe() {
        let mut p = Parameters::default();
        TotalExperiments.apply(&mut p, 1500.0);
        assert_eq!(p.total_experiments, 1500);
        assert!(TotalExperiments.curve_safe());
    }
}
