use super::Tunable;
use simlab::parameters::Parameters;

pub struct FailRate;
impl Tunable for FailRate {
    fn name(&self) -> &'static str { "fail_rate" }
    fn describe(&self) -> &'static str { "failure probability per instrument visit" }
    fn apply(&self, p: &mut Parameters, value: f64) { p.fail_rate = value; }
}

pub struct DistBalance;
impl Tunable for DistBalance {
    fn name(&self) -> &'static str { "dist_balance" }
    fn describe(&self) -> &'static str { "0.0 mixed benches → 1.0 specialized benches" }
    fn apply(&self, p: &mut Parameters, value: f64) { p.dist_balance = value; }
}

pub struct Burstiness;
impl Tunable for Burstiness {
    fn name(&self) -> &'static str { "burstiness" }
    fn describe(&self) -> &'static str { "0.0 steady stream → 0.5 Poisson → 1.0 tight bursts" }
    fn apply(&self, p: &mut Parameters, value: f64) { p.burstiness = value; }
}

pub struct Cyclicality;
impl Tunable for Cyclicality {
    fn name(&self) -> &'static str { "cyclicality" }
    fn describe(&self) -> &'static str { "0.0 flat rate → 1.0 full daytime arrival cycle (area-preserving)" }
    fn apply(&self, p: &mut Parameters, value: f64) { p.cyclicality = value; }
}

pub struct PeakHour;
impl Tunable for PeakHour {
    fn name(&self) -> &'static str { "peak_hour" }
    fn describe(&self) -> &'static str { "hour of day [0,24) where arrival cycle peaks" }
    fn apply(&self, p: &mut Parameters, value: f64) { p.peak_hour = value; }
}

pub struct OpenHour;
impl Tunable for OpenHour {
    fn name(&self) -> &'static str { "open_hour" }
    fn describe(&self) -> &'static str { "hour of day [0,24] the lab opens; equal to close_hour = round the clock" }
    fn apply(&self, p: &mut Parameters, value: f64) { p.open_hour = value; }
}

pub struct CloseHour;
impl Tunable for CloseHour {
    fn name(&self) -> &'static str { "close_hour" }
    fn describe(&self) -> &'static str { "hour of day [0,24] the lab closes: no new experiment starts after it" }
    fn apply(&self, p: &mut Parameters, value: f64) { p.close_hour = value; }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fail_rate_sets_field() {
        let mut p = Parameters::default();
        FailRate.apply(&mut p, 0.05);
        assert_eq!(p.fail_rate, 0.05);
    }

    #[test]
    fn dist_balance_sets_field() {
        let mut p = Parameters::default();
        DistBalance.apply(&mut p, 0.5);
        assert_eq!(p.dist_balance, 0.5);
    }

    #[test]
    fn cyclicality_and_peak_hour_set_fields() {
        let mut p = Parameters::default();
        Cyclicality.apply(&mut p, 0.7);
        PeakHour.apply(&mut p, 14.0);
        assert_eq!(p.cyclicality, 0.7);
        assert_eq!(p.peak_hour, 14.0);
    }
}
