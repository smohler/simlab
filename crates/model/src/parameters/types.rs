use crate::distributions::TimingDistribution;
use serde::{Deserialize, Serialize};


/// Wall‐clock‐to‐sim ratio: 0.1 s real = 1 min simulated.
pub const SIM_CLOCK_RATIO: f64 = 0.1;

/// Simulation runs for one wall‐clock week (in simulated minutes).
pub const SIM_DURATION_MINUTES: f64 = 7.0 * 24.0 * 60.0;

/// `remote = "Self"`: the derives become `Parameters::serialize`/`deserialize`, and `serde.rs`
/// implements the traits through them, so a file that predates `storage_time` is read by one rule
/// on every door (`serde.rs`, `older_storage_time`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, remote = "Self")]
pub struct Parameters {
    pub b2b_time: f64,
    pub i2i_time: f64,
    /// Minutes at storage: each plate's retrieval and return. A file without it times storage by
    /// its `single_short_time`, the one bin the two shared before Single/Short became a
    /// processing class, so it runs as it did (`serde.rs`).
    #[serde(default = "crate::parameters::defaults::unstated_storage_time")]
    pub storage_time: TimingDistribution,
    /// Minutes on a Single/Short processing instrument (a plate reader, say).
    pub single_short_time: TimingDistribution,
    pub single_long_time: TimingDistribution,
    pub multi_short_time: TimingDistribution,
    pub multi_long_time: TimingDistribution,
    /// Drawn once per sample per step, at processing nodes only — storage, measurement and
    /// trash never fail. Rerouted share is `1 - (1 - fail_rate)^(samples * steps)`, not
    /// per-visit. Inert under `cloud` (the container draws). No flag; use `-p` or `--sweep`.
    /// S-61; pinned by `paths/tests/denominator.rs`.
    pub fail_rate: f64,
    pub bpa_num: usize,
    pub ipb_num: usize,
    #[serde(default)]
    pub dist_balance: f64,
    /// DEPRECATED: replaced by `total_experiments` + curve params. Retained as a
    /// serde-loadable field so old parameter JSON still parses; ignored by the
    /// area-preserving demand generator; loading it warns (`Parameters::deprecations`).
    #[serde(default)]
    pub burst_size: usize,
    /// Total experiments over the window (the conserved AREA under the arrival
    /// curve). Mean rate = total_experiments / sim_duration. Input primitive;
    /// curve params only reshape WHEN these arrive, never how many.
    #[serde(default = "crate::parameters::defaults::default_total_experiments")]
    pub total_experiments: usize,
    /// Arrival burstiness in [0,1]: 0 = steady/regular stream (low inter-arrival
    /// variance), ~0.5 = Poisson (memoryless), 1 = tight clumps with long gaps.
    /// Stochastic clumping of arrivals under the rate curve (area-preserving).
    #[serde(default = "crate::parameters::defaults::default_burstiness")]
    pub burstiness: f64,
    /// Diurnal envelope depth in [0,1]: 0 = flat constant rate (N/T), 1 = full
    /// daytime arrival cycle peaking at `peak_hour`. Area-preserving (conserves N).
    #[serde(default = "crate::parameters::defaults::default_cyclicality")]
    pub cyclicality: f64,
    /// Hour of day [0,24) where the diurnal arrival cycle peaks (when
    /// `cyclicality` > 0). Default 8.0 (8am).
    #[serde(default = "crate::parameters::defaults::default_peak_hour")]
    pub peak_hour: f64,
    /// The hours of the day [0,24] the lab is staffed. Outside them no new experiment starts; one
    /// already under way runs on through its later steps, except on an instrument with hours of its own.
    /// Equal, or 0 and 24, is round the clock (the default is a working day, 8 to 18); `close_hour` before `open_hour` runs
    /// past midnight. Separate from `cyclicality`, which is when experiments ARRIVE.
    #[serde(default = "crate::parameters::defaults::default_open_hour")]
    pub open_hour: f64,
    #[serde(default = "crate::parameters::defaults::default_close_hour")]
    pub close_hour: f64,
    /// Minutes at the start of the run that are not COUNTED (issue #33): an experiment submitted
    /// before them runs as any other, so the lab is as loaded as it would be, but its outcome,
    /// its steps and its expiries are left out of the results. A run that starts empty reaches
    /// its steady state only after a while (a first round of plates seeded on one day). 0: none.
    #[serde(default = "crate::parameters::defaults::default_warmup")]
    pub warmup: f64,
    /// Submit the generated work as ONE batch at this minute (issue #75), none arriving after, as
    /// in a lab that collects a day's experiments and runs them together. `None` (the default):
    /// arrivals spread over the window by the curve. The same experiments either way (the curve's
    /// draws are made and then set aside). A minute outside the lab hours waits for the next
    /// opening, as any arrival does: under the default 08:00 to 18:00 a batch at 0 starts at 480,
    /// which is why `--day-batch` with no minute submits it at [`Parameters::first_opening`].
    /// An experiment file's work keeps its own submit times.
    #[serde(default = "crate::parameters::defaults::default_day_batch")]
    pub day_batch: Option<f64>,
    pub samples: usize,
    pub steps: usize,
    pub samples_min: usize,
    pub samples_max: usize,
    pub steps_min: usize,
    pub steps_max: usize,
    /// Shape of the per-experiment sample count. `None` = draw uniformly from
    /// `[samples_min, samples_max]`; `Some(d)` = draw from `d`, clamped to that
    /// range. A distribution therefore OVERRIDES the range's shape, which is why
    /// it must be absent rather than a default constant — a `constant(1)` clamped
    /// into an open range always yields `samples_min`, making `samples_max` inert.
    #[serde(default)]
    pub samples_distribution: Option<TimingDistribution>,
    /// Shape of the per-experiment step count. See `samples_distribution`.
    #[serde(default)]
    pub steps_distribution: Option<TimingDistribution>,
    pub downtime: f64,
    pub storage_capacity: usize,
    #[serde(default = "crate::parameters::defaults::default_scheduler_type")]
    pub scheduler_type: String,
    /// What the CP-SAT planner (`planned:cpsat`, `replanned:cpsat`) minimises (issue #83):
    /// `time_to_result` (the total of each experiment's time to result) or `makespan` (when the
    /// day's last result is in). The simulation planner (`planned:<rule>`) has no objective: it is
    /// the rule's own run, and this is not read for it.
    #[serde(default = "crate::parameters::defaults::default_plan_objective")]
    pub plan_objective: String,
    /// How long the CP-SAT planner searches, each time it plans: CP-SAT's deterministic time
    /// (OR-tools calibrates a unit to about a second of one worker), so one budget gives one plan
    /// on any machine. Not read by the simulation planner.
    #[serde(default = "crate::parameters::defaults::default_plan_budget")]
    pub plan_budget: f64,
    #[serde(default = "crate::parameters::defaults::default_sim_duration")]
    pub sim_duration: Option<f64>,
    #[serde(default = "crate::parameters::defaults::default_priority_min")]
    pub priority_min: u8,
    #[serde(default = "crate::parameters::defaults::default_priority_max")]
    pub priority_max: u8,
    /// Minimum deadline slack (minutes past arrival) for the independent
    /// deadline draw. Decoupled from complexity: a due date, not a work
    /// estimate. See `demand::event_at`.
    #[serde(default = "crate::parameters::defaults::default_deadline_slack_min")]
    pub deadline_slack_min: f64,
    #[serde(default = "crate::parameters::defaults::default_deadline_slack_max")]
    pub deadline_slack_max: f64,
    #[serde(default = "crate::parameters::defaults::default_trash_probability")]
    pub trash_probability: f64,
    /// Relative weights of the processing classes a generated step may name, in the order
    /// [Single/Long, Multi/Short, Multi/Long, Single/Short] (storage and trash are never
    /// processing steps). A file may give three, the fourth then 0 (`mix.rs`).
    /// A step's class is drawn with probability weight / sum, from these weights ALONE: the
    /// lab's instrument counts never enter, so changing the facility never changes the work an
    /// experiment asks for. Only the ratios matter ([2, 1, 1] = [1, 0.5, 0.5]). A weight of 0
    /// excludes a class; a class with positive weight that the facility lacks is refused by name.
    /// Default [1, 1, 1, 0].
    #[serde(default = "crate::parameters::defaults::default_class_mix", with = "crate::parameters::mix")]
    pub class_mix: [f64; 4],
    /// The random layout's share of each instrument class: [Storage, Single/Long, Multi/Short,
    /// Multi/Long, Trash, Single/Short]. Must sum to 1.0. Storage is where every experiment starts
    /// and ends; Single/Short (a plate reader, say) is a processing class. A file may give five
    /// shares, Single/Short then 0 (`ratios.rs`). Default 20% each to the first five, none to
    /// Single/Short.
    #[serde(default = "crate::parameters::defaults::default_node_type_ratios", with = "crate::parameters::ratios")]
    pub node_type_ratios: [f64; 6],
    /// Opt-in periodic demand: number of RECURRING experiment streams layered on
    /// top of the `total_experiments` aperiodic events. Each stream re-arrives
    /// every `periodic_period` minutes over [0,T). Default 0 = pure aperiodic
    /// (today's behavior). The aperiodic N is conserved (area invariant); these
    /// are additional periodic arrivals carrying a real `DemandEvent.period`.
    #[serde(default = "crate::parameters::defaults::default_periodic_experiments")]
    pub periodic_experiments: usize,
    /// Recurrence period (minutes) for the periodic streams (when
    /// `periodic_experiments` > 0). A real, complexity-independent period so RMS
    /// ranks on rate.
    #[serde(default = "crate::parameters::defaults::default_periodic_period")]
    pub periodic_period: f64,
    /// Upper end of the per-stream period range (rebuild slice 7a). Each recurring stream draws
    /// its OWN period T uniformly from `[periodic_period, periodic_period_max)`, so rms has
    /// tasks of different rates to order. `0` (the default) or anything not above
    /// `periodic_period` = every stream recurs at `periodic_period`, as before.
    #[serde(default = "crate::parameters::defaults::default_periodic_period_max")]
    pub periodic_period_max: f64,
    /// Opt-in proportional SHARE range: each experiment draws an independent
    /// ticket entitlement in `[ticket_min, ticket_max)`. Decoupled from
    /// complexity, so lottery/stride/cfs/wfq weight on a real share.
    /// `ticket_max == 0` (default) = no share assigned: a rule that needs one gives each experiment
    /// one ticket, and the run reports it (selecting the rule switches the draw on).
    #[serde(default = "crate::parameters::defaults::default_ticket_min")]
    pub ticket_min: usize,
    #[serde(default = "crate::parameters::defaults::default_ticket_max")]
    pub ticket_max: usize,
    /// DEPRECATED (rebuild slice 7b): the random service-time label range. The stream is gone,
    /// because sjf, ljf, srtf, lrtf and hrrn rank on the experiment's real planned work
    /// (`paths::work`). Retained as serde-loadable fields so old parameter JSON still parses;
    /// ignored by the demand generator, and a non-default `service_max` warns on load
    /// (`deprecations`).
    #[serde(default = "crate::parameters::defaults::default_service_min")]
    pub service_min: f64,
    #[serde(default = "crate::parameters::defaults::default_service_max")]
    pub service_max: f64,
    /// DEPRECATED (rebuild slice 10): the random step-weight label range. The stream is gone:
    /// heft ranks on the plan's own minutes and coffman on its DAG (`paths::work`,
    /// `scheduler/timing/length/coffman.rs`). Retained as serde-loadable fields so old parameter
    /// JSON still parses; ignored by the demand generator, and a non-default `step_weight_max`
    /// warns on load (`deprecations`).
    #[serde(default = "crate::parameters::defaults::default_step_weight_min")]
    pub step_weight_min: f64,
    #[serde(default = "crate::parameters::defaults::default_step_weight_max")]
    pub step_weight_max: f64,
}

impl Parameters {
    /// The classes the random layout lays out, in `node_type_ratios` order: the five it always
    /// had, and Single/Short only when its share is above 0. A spread above 0 gives whole benches
    /// to each class in turn (`layout.rs`), so a Single/Short slot with no share would still take
    /// every sixth bench; left out, a layout that gives it none is the one it was before.
    pub fn node_types(&self) -> Vec<crate::graph::NodeTraits> {
        let mut types = crate::graph::default_node_types();
        if self.node_type_ratios[super::SINGLE_SHORT_SHARE] > 0.0 {
            types.push(crate::graph::SINGLE_SHORT_TRAITS);
        }
        types
    }

    /// Resolved simulation window T (minutes). The single point where the
    /// `SIM_DURATION_MINUTES` default is applied: every consumer needing the
    /// window calls this rather than referencing the constant directly.
    pub fn duration(&self) -> f64 {
        self.sim_duration.unwrap_or(SIM_DURATION_MINUTES)
    }

    /// Mean arrival rate (experiments per minute) = N / T. A REPORTED quantity,
    /// never an input: curve params reshape when the N arrivals land, not how
    /// many. Returns 0.0 for a zero-length window.
    pub fn mean_rate(&self) -> f64 {
        let t = self.duration();
        if t > 0.0 { self.total_experiments as f64 / t } else { 0.0 }
    }

    // The JSON cluster (from_file, deprecations,
    // validate_node_type_ratios, to_template_json, to_template_with_examples)
    // moved to parameters/serde.rs. The move was behaviour-preserving: they are
    // still inherent methods on Parameters, so no call site changed. They shared
    // no fields with the derived accessors above, which is what made this file
    // LCOM 4 against a limit of 2.
}
