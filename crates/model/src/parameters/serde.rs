//! JSON loading, validation and template emission for `Parameters`.
//!
//! Moved out of `types.rs`, behaviour-preserving — every function here is the
//! verbatim body it had as an inherent method, and the call sites are unchanged
//! because these are still inherent methods on `Parameters`.
//!
//! The split is what `just check` was asking for: `types.rs` held two unrelated
//! method clusters on one struct, which is LCOM 4 (max 2). One cluster reads
//! individual fields to derive a value (`duration`, `mean_rate`, `node_types`);
//! this one treats the struct as a whole document to parse, validate and print.
//! They share no fields, so they are two responsibilities, and separating them
//! is the fix rather than a cosmetic reshuffle.
//!
//! The legacy-field warnings moved on to `deprecated.rs` (rebuild slice 12, behaviour-preserving
//! apart from three methods becoming one `deprecations`): three methods each reading its own
//! fields were three components here.

use super::types::Parameters;
use crate::distributions::TimingDistribution;
use std::path::PathBuf;

impl serde::Serialize for Parameters {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Parameters::serialize(self, s)
    }
}

/// Every door reads a `Parameters` here: the derived reader, then the one rule for a file that
/// predates `storage_time` ([`older_storage_time`]).
impl<'de> serde::Deserialize<'de> for Parameters {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut p = Parameters::deserialize(d)?;
        older_storage_time(&mut p);
        Ok(p)
    }
}

/// A file that states no `storage_time` was written when storage and Single/Short shared one bin,
/// `single_short_time`: storage takes that bin's value, so the file runs exactly as it did. The
/// value is copied, never linked, so changing Single/Short's time later leaves storage alone.
fn older_storage_time(p: &mut Parameters) {
    let unstated = matches!(
        p.storage_time,
        TimingDistribution::Full { params: crate::distributions::DistributionParams::Constant { value }, .. } if value.is_nan()
    );
    if unstated {
        p.storage_time = p.single_short_time.clone();
    }
}

impl Parameters {
    pub fn from_file(path: &PathBuf) -> Result<Self, String> {
        let data = std::fs::read_to_string(path)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        let params: Self = serde_json::from_str(&data)
            .map_err(|e| format!("invalid json in {}: {e}", path.display()))?;
        params.validate()?;
        for msg in params.deprecations() {
            crate::journal::say(format!("warning: {msg}"));
        }
        Ok(params)
    }

    /// Every check `from_file` runs, on a `Parameters` from anywhere (S-166). A file is not
    /// the only door — `POST /api/simulate`, `POST /api/deploy` and the wasm entry each build
    /// one from the wire — and while this was reachable from `from_file` alone, the page's own
    /// default facility answered 200 and built a lab missing a whole instrument type.
    pub fn validate(&self) -> Result<(), String> {
        self.validate_for_file()?;
        self.check_sizes()?;
        self.check_day_batch()
    }

    /// [`Parameters::validate`] for a run whose work is an experiment FILE on the random layout:
    /// every check but the ceilings on the work the file replaces (`check_frame`, issue #62).
    pub fn validate_for_file(&self) -> Result<(), String> {
        self.check_ratio_ranges()?;
        self.check_ratio_sum()?;
        self.check_bench_holds_every_type()?;
        self.check_ticket_floor()?;
        self.check_hours()?;
        self.check_class_mix()?;
        self.check_layout_size()?;
        self.check_plan()?;
        self.check_frame()
    }

    fn check_hours(&self) -> Result<(), String> {
        for (name, hour) in [("open_hour", self.open_hour), ("close_hour", self.close_hour)] {
            if !(0.0..=24.0).contains(&hour) {
                return Err(format!("{name} = {hour} is out of range [0, 24]"));
            }
        }
        if !(self.warmup >= 0.0 && self.warmup.is_finite()) {
            return Err(format!("warmup = {} must be 0 or more minutes", self.warmup));
        }
        Ok(())
    }

    /// The class weights must be finite, non-negative and not all zero: a step has to name
    /// some class, and a NaN or negative weight would make the draw silently pick one.
    fn check_class_mix(&self) -> Result<(), String> {
        for (name, &w) in super::CLASS_MIX_NAMES.iter().zip(&self.class_mix) {
            if !w.is_finite() || w < 0.0 {
                return Err(format!("class_mix weight for {name} = {w} must be finite and not negative"));
            }
        }
        if self.class_mix.iter().sum::<f64>() <= 0.0 {
            return Err("class_mix is all zero: no class would be drawn for a processing step; give at least one class a positive weight".into());
        }
        Ok(())
    }

    /// A share is at least one ticket: `assign_tickets` draws from `[ticket_min, ticket_max)`,
    /// so a floor of 0 draws shares of 0, which is no share, and the week saved as a file would
    /// be refused by its own loader (`protocol::validate`). Refused even while the range is off,
    /// because selecting a rule that ranks on tickets switches it on from this floor.
    fn check_ticket_floor(&self) -> Result<(), String> {
        if self.ticket_min >= 1 {
            return Ok(());
        }
        Err("ticket_min = 0 would draw shares of 0 tickets, which is no share; set ticket_min to at least 1".into())
    }

    /// A bench needs one slot per instrument type the ratios ask for (S-118). Below that,
    /// every `ipb_num * ratio` rounds to zero and the layout has to invent a mix nobody
    /// requested: `{"bpa_num":2,"ipb_num":2}` built a facility of four TRASH CANS, and the
    /// walk's first request for storage panicked all 30 schedulers with `no nodes of
    /// traits`. Refused rather than rounded, because a lab of bins is not a smaller lab.
    fn check_bench_holds_every_type(&self) -> Result<(), String> {
        let asked = self.node_type_ratios.iter().filter(|&&r| r > 0.0).count();
        if self.ipb_num >= asked {
            return Ok(());
        }
        Err(format!(
            "ipb_num = {} cannot host the {asked} instrument types node_type_ratios asks for; \
             raise ipb_num to {asked} or set the ratios you do not want to 0.0",
            self.ipb_num
        ))
    }

    fn check_ratio_ranges(&self) -> Result<(), String> {
        for (i, &ratio) in self.node_type_ratios.iter().enumerate() {
            if !(0.0..=1.0).contains(&ratio) {
                return Err(format!(
                    "node_type_ratios[{}] = {:.3} is out of range [0.0, 1.0]",
                    i, ratio
                ));
            }
        }
        Ok(())
    }

    fn check_ratio_sum(&self) -> Result<(), String> {
        let sum: f64 = self.node_type_ratios.iter().sum();
        let tolerance = 0.001;
        if (sum - 1.0).abs() > tolerance {
            return Err(format!(
                "node_type_ratios must sum to 1.0 (±{:.3}), but sum is {:.6}",
                tolerance, sum
            ));
        }
        Ok(())
    }

    pub fn to_template_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("serialization of Parameters should never fail")
    }

    /// Generate template with distribution examples in comments
    pub fn to_template_with_examples(&self) -> String {
        format!("{}\n\n{}", self.to_template_json(), TEMPLATE_EXAMPLES)
    }
}

const TEMPLATE_EXAMPLES: &str = r#"
{
  "_comment": "All processing times use distribution format with type and params",
  "_examples": {
    "constant": {"type": "constant", "params": {"value": 5.0}},
    "normal": {"type": "normal", "params": {"mean": 5.0, "std_dev": 0.5}},
    "lognormal": {"type": "lognormal", "params": {"mu": 1.6, "sigma": 0.2}},
    "uniform": {"type": "uniform", "params": {"min": 4.0, "max": 6.0}},
    "exponential": {"type": "exponential", "params": {"lambda": 0.2}},
    "gamma": {"type": "gamma", "params": {"shape": 2.0, "scale": 2.5}}
  },
  "_node_type_ratios_comment": "Array of 5 or 6 ratios [Storage, Single/Long, Multi/Short, Multi/Long, Trash, Single/Short] that must sum to 1.0; with 5, Single/Short has none. Controls the proportion of each instrument class in the random layout. Example: [0.3, 0.2, 0.2, 0.1, 0.1, 0.1] = 30% storage, 20% Single/Long (incubators, washers; where the random layout measures a generated experiment), 20% Multi/Short (centrifuges, say), 10% Multi/Long (liquid handlers), 10% disposal (Trash), 10% Single/Short (single-plate readers). Affects facility utilization ceiling."
}"#;
