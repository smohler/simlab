//! Warnings for legacy parameter fields that still load but do nothing. Moved out of `serde.rs`
//! (rebuild slice 12) so each file holds one cohesive cluster; one method, because three methods
//! each reading its own fields were three components.

use super::types::Parameters;

impl Parameters {
    /// One warning per legacy field a loaded file still carries with a non-default value: the
    /// `burst_size` swap to `total_experiments`, and the deleted `service_min`/`service_max`
    /// and `step_weight_min`/`step_weight_max` ranges, which are ignored. Empty at the defaults.
    pub fn deprecations(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.burst_size != 0 {
            out.push(format!("`burst_size` ({}) is deprecated and ignored; use `total_experiments`.", self.burst_size));
        }
        if self.service_max != 0.0 {
            out.push(format!(
                "`service_min`/`service_max` ({}, {}) are deprecated and ignored; sjf, ljf, srtf, lrtf and hrrn rank on each experiment's real planned work.",
                self.service_min, self.service_max
            ));
        }
        if self.step_weight_max != 0.0 {
            out.push(format!(
                "`step_weight_min`/`step_weight_max` ({}, {}) are deprecated and ignored; heft ranks on each step's planned minutes and coffman on the experiment DAG.",
                self.step_weight_min, self.step_weight_max
            ));
        }
        out
    }
}
