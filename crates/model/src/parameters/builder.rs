use crate::distributions::TimingDistribution;
use crate::parameters::defaults::*;
use crate::parameters::types::Parameters;

pub(crate) type TimingDefaults = (f64, f64, TimingDistribution, TimingDistribution, TimingDistribution, TimingDistribution);
pub(crate) type ReliabilityDefaults = (f64, f64);
pub(crate) type FacilityDefaults = (usize, usize, f64, usize);
pub(crate) type WorkloadDefaults = (usize, usize, usize, usize, usize, usize);
pub(crate) type PriorityDefaults = (u8, u8);

pub(crate) fn default_parameter_groups() -> (TimingDefaults, ReliabilityDefaults, FacilityDefaults, WorkloadDefaults, PriorityDefaults) {
    let timing = (
        DEFAULT_B2B_TIME,
        DEFAULT_I2I_TIME,
        default_timing_single_short(),
        default_timing_single_long(),
        default_timing_multi_short(),
        default_timing_multi_long(),
    );
    let reliability = (DEFAULT_FAIL_RATE, DEFAULT_DOWNTIME);
    let facility = (DEFAULT_BPA_NUM, DEFAULT_IPB_NUM, DEFAULT_DIST_BALANCE, DEFAULT_STORAGE_CAPACITY);
    let workload = (DEFAULT_SAMPLES, DEFAULT_STEPS, DEFAULT_SAMPLES_MIN, DEFAULT_SAMPLES_MAX, DEFAULT_STEPS_MIN, DEFAULT_STEPS_MAX);
    let priority = (DEFAULT_PRIORITY_MIN, DEFAULT_PRIORITY_MAX);
    (timing, reliability, facility, workload, priority)
}

pub(crate) fn build_parameters_from_groups(groups: (
    TimingDefaults,
    ReliabilityDefaults,
    FacilityDefaults,
    WorkloadDefaults,
    PriorityDefaults,
)) -> Parameters {
    let mut p = base_parameters_structure(groups.0);
    apply_reliability_defaults(&mut p, groups.1);
    apply_facility_defaults(&mut p, groups.2);
    apply_workload_defaults(&mut p, groups.3);
    apply_priority_defaults(&mut p, groups.4);
    p
}

fn base_parameters_structure(timing: TimingDefaults) -> Parameters {
    let mut p = empty_parameters_struct();
    apply_timing_to_parameters(&mut p, timing);
    p
}

fn empty_parameters_struct() -> Parameters {
    let mut p = minimal_params_base();
    set_timing_distributions(&mut p);
    p
}

#[allow(clippy::too_many_lines)]
fn minimal_params_base() -> Parameters {
    use crate::distributions::TimingDistribution;
    Parameters {
        b2b_time: DEFAULT_B2B_TIME,
        i2i_time: DEFAULT_I2I_TIME,
        storage_time: TimingDistribution::constant(0.0),
        single_short_time: TimingDistribution::constant(0.0),
        single_long_time: TimingDistribution::constant(0.0),
        multi_short_time: TimingDistribution::constant(0.0),
        multi_long_time: TimingDistribution::constant(0.0),
        fail_rate: DEFAULT_FAIL_RATE,
        downtime: DEFAULT_DOWNTIME,
        bpa_num: DEFAULT_BPA_NUM,
        ipb_num: DEFAULT_IPB_NUM,
        dist_balance: DEFAULT_DIST_BALANCE,
        burst_size: 0, // deprecated; retained only for legacy JSON deserialization
        total_experiments: crate::parameters::defaults::default_total_experiments(),
        burstiness: crate::parameters::defaults::default_burstiness(),
        cyclicality: crate::parameters::defaults::default_cyclicality(),
        peak_hour: crate::parameters::defaults::default_peak_hour(),
        open_hour: DEFAULT_OPEN_HOUR,
        close_hour: DEFAULT_CLOSE_HOUR,
        warmup: DEFAULT_WARMUP,
        day_batch: crate::parameters::defaults::default_day_batch(),
        samples: DEFAULT_SAMPLES,
        steps: DEFAULT_STEPS,
        samples_min: DEFAULT_SAMPLES_MIN,
        samples_max: DEFAULT_SAMPLES_MAX,
        steps_min: DEFAULT_STEPS_MIN,
        steps_max: DEFAULT_STEPS_MAX,
        samples_distribution: None,
        steps_distribution: None,
        storage_capacity: DEFAULT_STORAGE_CAPACITY,
        scheduler_type: default_scheduler_type(),
        plan_objective: default_plan_objective(),
        plan_budget: default_plan_budget(),
        sim_duration: None,
        priority_min: DEFAULT_PRIORITY_MIN,
        priority_max: DEFAULT_PRIORITY_MAX,
        deadline_slack_min: default_deadline_slack_min(),
        deadline_slack_max: default_deadline_slack_max(),
        trash_probability: DEFAULT_TRASH_PROBABILITY,
        class_mix: default_class_mix(),
        node_type_ratios: DEFAULT_NODE_TYPE_RATIOS,
        periodic_experiments: default_periodic_experiments(),
        periodic_period: default_periodic_period(),
        periodic_period_max: default_periodic_period_max(),
        ticket_min: default_ticket_min(),
        ticket_max: default_ticket_max(),
        service_min: default_service_min(),
        service_max: default_service_max(),
        step_weight_min: default_step_weight_min(),
        step_weight_max: default_step_weight_max(),
    }
}

fn set_timing_distributions(p: &mut Parameters) {
    p.storage_time = default_timing_storage();
    p.single_short_time = default_timing_single_short();
    p.single_long_time = default_timing_single_long();
    p.multi_short_time = default_timing_multi_short();
    p.multi_long_time = default_timing_multi_long();
}

fn apply_timing_to_parameters(p: &mut Parameters, t: TimingDefaults) {
    p.b2b_time = t.0;
    p.i2i_time = t.1;
    p.single_short_time = t.2;
    p.single_long_time = t.3;
    p.multi_short_time = t.4;
    p.multi_long_time = t.5;
}

fn apply_reliability_defaults(p: &mut Parameters, r: ReliabilityDefaults) {
    p.fail_rate = r.0;
    p.downtime = r.1;
}

fn apply_facility_defaults(p: &mut Parameters, f: FacilityDefaults) {
    p.bpa_num = f.0;
    p.ipb_num = f.1;
    p.dist_balance = f.2;
    p.storage_capacity = f.3;
}

fn apply_workload_defaults(p: &mut Parameters, w: WorkloadDefaults) {
    p.samples = w.0;
    p.steps = w.1;
    p.samples_min = w.2;
    p.samples_max = w.3;
    p.steps_min = w.4;
    p.steps_max = w.5;
}

fn apply_priority_defaults(p: &mut Parameters, pr: PriorityDefaults) {
    p.priority_min = pr.0;
    p.priority_max = pr.1;
}
