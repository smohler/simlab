//! Derived metadata for a parameter instance: figures computed from the
//! independent inputs, none of them settable. Kept out of `types.rs` because
//! that file already split once on LCOM (the derived-accessor cluster vs the
//! JSON cluster in `serde.rs`); these read the timing/reliability fields, which
//! neither of those clusters touch.
//!
//! Every figure is closed-form: `TimingDistribution::mean()` is analytic for all
//! seven families (`moments.rs`), so nothing here samples an rng.

use super::types::Parameters;
use crate::distributions::TimingDistribution;

impl Parameters {
    /// Sum of the transport timing knobs (minutes per hop): inter-bench plus
    /// intra-bench. A per-hop cost, so this is the config's transport magnitude,
    /// not a per-experiment total.
    pub fn transit_time_total(&self) -> f64 {
        self.b2b_time + self.i2i_time
    }

    /// Sum of the duration knobs an experiment can spend NOT moving: the five node-execution
    /// means (storage and the four processing classes) plus `downtime`. Downtime counts because a
    /// failed node holds the sample as surely as a running one does.
    pub fn processing_time_total(&self) -> f64 {
        self.storage_time.mean()
            + self.single_short_time.mean()
            + self.single_long_time.mean()
            + self.multi_short_time.mean()
            + self.multi_long_time.mean()
            + self.downtime
    }

    /// Transport's share of total configured time: `T / (T + P)`. Near 0 = a
    /// facility whose cost is all instrument time, near 1 = one whose cost is
    /// all moving samples around. Returns 0.0 when every timing knob is zero.
    pub fn transit_fraction(&self) -> f64 {
        let (t, p) = (self.transit_time_total(), self.processing_time_total());
        let total = t + p;
        if total > 0.0 { t / total } else { 0.0 }
    }

    /// Retarget `transit_fraction` to `f`, holding the time budget `T + P`
    /// FIXED. Only the transport/processing SPLIT moves, so a sweep over `f`
    /// isolates the ratio from the overall magnitude — raising `b2b_time`
    /// directly would confound the two. `f` is clamped to [0,1]; 0 makes
    /// transit instant, 1 makes processing instant.
    ///
    /// Each group is rescaled by a single factor, so the mix WITHIN a group
    /// (`b2b:i2i`, and the five node times against each other) is preserved.
    pub fn set_transit_fraction(&mut self, f: f64) {
        let f = f.clamp(0.0, 1.0);
        let budget = self.transit_time_total() + self.processing_time_total();
        self.rescale_transit(f * budget);
        self.rescale_processing((1.0 - f) * budget);
    }

    /// Scale both hop times to sum to `target`. An all-zero transit config has
    /// no mix to preserve, so it splits evenly.
    fn rescale_transit(&mut self, target: f64) {
        let cur = self.transit_time_total();
        if cur > 0.0 {
            let k = target / cur;
            self.b2b_time *= k;
            self.i2i_time *= k;
        } else {
            self.b2b_time = target / 2.0;
            self.i2i_time = target / 2.0;
        }
    }

    /// Scale the five node times and `downtime` to sum to `target`.
    // ponytail: scaling collapses each node time to a constant at its scaled
    // mean — a non-constant shape is lost. Fine for a ratio sweep (only the
    // mean enters T/P); give `TimingDistribution` a `scaled()` if a sweep ever
    // needs to hold a distribution's shape.
    fn rescale_processing(&mut self, target: f64) {
        let cur = self.processing_time_total();
        let k = if cur > 0.0 { target / cur } else { 0.0 };
        let fallback = target / 6.0;
        self.downtime = if cur > 0.0 { self.downtime * k } else { fallback };
        for (field, mean) in self.node_time_means() {
            *field = TimingDistribution::constant(if cur > 0.0 { mean * k } else { fallback });
        }
    }

    /// The five node-time fields paired with their current means, so a rescale
    /// reads every mean before it overwrites any of them.
    fn node_time_means(&mut self) -> [(&mut TimingDistribution, f64); 5] {
        let means = [
            self.storage_time.mean(),
            self.single_short_time.mean(),
            self.single_long_time.mean(),
            self.multi_short_time.mean(),
            self.multi_long_time.mean(),
        ];
        [
            (&mut self.storage_time, means[0]),
            (&mut self.single_short_time, means[1]),
            (&mut self.single_long_time, means[2]),
            (&mut self.multi_short_time, means[3]),
            (&mut self.multi_long_time, means[4]),
        ]
    }
}

#[cfg(test)]
mod tests;
