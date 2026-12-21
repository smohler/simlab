use crate::distributions::TimingDistribution;

/// Default simulation parameter values (all times in minutes).
pub const DEFAULT_B2B_TIME: f64 = 2.0;
pub const DEFAULT_I2I_TIME: f64 = 0.5;
pub const DEFAULT_STORAGE_TIME: f64 = 5.0;
pub const DEFAULT_SINGLE_SHORT_TIME: f64 = 5.0;
pub const DEFAULT_SINGLE_LONG_TIME: f64 = 30.0;
pub const DEFAULT_MULTI_SHORT_TIME: f64 = 15.0;
pub const DEFAULT_MULTI_LONG_TIME: f64 = 45.0;
pub const DEFAULT_FAIL_RATE: f64 = 0.02;
pub const DEFAULT_BPA_NUM: usize = 10;
pub const DEFAULT_IPB_NUM: usize = 10;
pub const DEFAULT_DIST_BALANCE: f64 = 0.0;
/// Default total experiments over the week window (~parity with the prior
/// implicit burst-driven volume of ~900/week at the medium facility).
pub const DEFAULT_TOTAL_EXPERIMENTS: usize = 900;
/// Default diurnal cycle depth: full working-hours swing (preserves prior realism).
pub const DEFAULT_CYCLICALITY: f64 = 1.0;
/// Default peak arrival hour: 8am (matches prior burst_frequency peak).
pub const DEFAULT_PEAK_HOUR: f64 = 8.0;
/// Default staffed hours: a working day, 08:00 to 18:00. Most labs load instruments only while
/// someone is there, and a week run round the clock forecasts more than they get; a lab that runs
/// unattended says so (`open_hour = close_hour`, or 0 and 24).
pub const DEFAULT_OPEN_HOUR: f64 = 8.0;
pub const DEFAULT_CLOSE_HOUR: f64 = 18.0;
pub const DEFAULT_SAMPLES: usize = 1;
pub const DEFAULT_STEPS: usize = 1;
pub const DEFAULT_SAMPLES_MIN: usize = 1;
pub const DEFAULT_SAMPLES_MAX: usize = 1;
pub const DEFAULT_STEPS_MIN: usize = 1;
pub const DEFAULT_STEPS_MAX: usize = 1;
pub const DEFAULT_DOWNTIME: f64 = 60.0;
pub const DEFAULT_STORAGE_CAPACITY: usize = 50;
pub const DEFAULT_PRIORITY_MIN: u8 = 0;
pub const DEFAULT_PRIORITY_MAX: u8 = 0;
pub const DEFAULT_TRASH_PROBABILITY: f64 = 0.20;
/// Deadline slack window (minutes past arrival). Wide + complexity-independent
/// so a simple experiment can carry an earlier due date than a complex one.
pub const DEFAULT_DEADLINE_SLACK_MIN: f64 = 60.0;
pub const DEFAULT_DEADLINE_SLACK_MAX: f64 = 480.0;

/// Default node type ratios: [Storage, Single/Long, Multi/Short, Multi/Long, Trash, Single/Short].
/// 20% each to the five classes the random layout always had, and none to Single/Short, so the
/// default layout is the one it was before Single/Short became a processing class.
pub const DEFAULT_NODE_TYPE_RATIOS: [f64; 6] = [0.2, 0.2, 0.2, 0.2, 0.2, 0.0];

/// The default rule is fcfs (rebuild slice 1; it was `greedy`, now the load-only alias of
/// `random`): a random router as the default made every "vs default" comparison noisy.
pub fn default_scheduler_type() -> String {
    "fcfs".to_string()
}

/// CP-SAT plans for the total time to result unless told the makespan.
pub fn default_plan_objective() -> String {
    "time_to_result".to_string()
}

/// Five units of CP-SAT's deterministic time per plan.
pub const DEFAULT_PLAN_BUDGET: f64 = 5.0;

pub fn default_plan_budget() -> f64 {
    DEFAULT_PLAN_BUDGET
}

pub fn default_sim_duration() -> Option<f64> {
    None
}

pub fn default_priority_min() -> u8 {
    DEFAULT_PRIORITY_MIN
}

pub fn default_priority_max() -> u8 {
    DEFAULT_PRIORITY_MAX
}

pub fn default_trash_probability() -> f64 {
    DEFAULT_TRASH_PROBABILITY
}

pub fn default_deadline_slack_min() -> f64 {
    DEFAULT_DEADLINE_SLACK_MIN
}

pub fn default_deadline_slack_max() -> f64 {
    DEFAULT_DEADLINE_SLACK_MAX
}

/// Default burstiness: 0.5 = Poisson (memoryless), preserving prior behavior.
pub fn default_burstiness() -> f64 {
    0.5
}

pub fn default_total_experiments() -> usize {
    DEFAULT_TOTAL_EXPERIMENTS
}

pub fn default_cyclicality() -> f64 {
    DEFAULT_CYCLICALITY
}

pub fn default_peak_hour() -> f64 {
    DEFAULT_PEAK_HOUR
}

pub fn default_open_hour() -> f64 {
    DEFAULT_OPEN_HOUR
}

pub fn default_close_hour() -> f64 {
    DEFAULT_CLOSE_HOUR
}

/// No warm-up: every experiment counts.
pub const DEFAULT_WARMUP: f64 = 0.0;

pub fn default_warmup() -> f64 {
    DEFAULT_WARMUP
}

/// No day batch: arrivals spread over the window.
pub fn default_day_batch() -> Option<f64> {
    None
}

/// Equal weight on [Single/Long, Multi/Short, Multi/Long], none on Single/Short: the random
/// layout holds no Single/Short processing instrument, and a run that weights none draws as before.
pub fn default_class_mix() -> [f64; 4] {
    [1.0, 1.0, 1.0, 0.0]
}

pub fn default_node_type_ratios() -> [f64; 6] {
    DEFAULT_NODE_TYPE_RATIOS
}

/// Default periodic streams: 0 = pure aperiodic demand (baseline preserved).
pub fn default_periodic_experiments() -> usize {
    0
}

/// Default share floor: 1 ticket (every experiment owed at least one slice).
pub fn default_ticket_min() -> usize {
    1
}

/// Default share ceiling: 0 = share draw OFF (a rule that needs shares gives each experiment one ticket).
pub fn default_ticket_max() -> usize {
    0
}

/// Default service-time floor (minutes) when the draw is enabled.
pub fn default_service_min() -> f64 {
    10.0
}

/// Default service ceiling: 0 = service draw OFF; the `service_min`/`service_max` range is deprecated and ignored.
pub fn default_service_max() -> f64 {
    0.0
}

/// Default (deprecated) step-weight floor.
pub fn default_step_weight_min() -> f64 {
    1.0
}

/// Default (deprecated) step-weight ceiling: 0 = no label.
pub fn default_step_weight_max() -> f64 {
    0.0
}

/// Default recurrence period (minutes) for periodic streams: 240 = every 4h.
pub fn default_periodic_period() -> f64 {
    240.0
}

/// Default upper end of the per-stream period range: 0 = off, every stream recurs at
/// `periodic_period`.
pub fn default_periodic_period_max() -> f64 {
    0.0
}

pub fn default_timing_storage() -> TimingDistribution {
    TimingDistribution::constant(DEFAULT_STORAGE_TIME)
}

/// What a file that states no `storage_time` reads as until `serde.rs` replaces it with the file's
/// `single_short_time`: a constant no JSON can spell (NaN), so it is never mistaken for a value.
pub fn unstated_storage_time() -> TimingDistribution {
    TimingDistribution::constant(f64::NAN)
}

pub fn default_timing_single_short() -> TimingDistribution {
    TimingDistribution::constant(DEFAULT_SINGLE_SHORT_TIME)
}

pub fn default_timing_single_long() -> TimingDistribution {
    TimingDistribution::constant(DEFAULT_SINGLE_LONG_TIME)
}

pub fn default_timing_multi_short() -> TimingDistribution {
    TimingDistribution::constant(DEFAULT_MULTI_SHORT_TIME)
}

pub fn default_timing_multi_long() -> TimingDistribution {
    TimingDistribution::constant(DEFAULT_MULTI_LONG_TIME)
}
