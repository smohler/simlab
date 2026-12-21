//! Contract test: the JSON the web panel emits must deserialize into `Parameters`
//! with EVERY field landing a non-default value.
//!
//! `Parameters` is `#[serde(default)]` with NO `deny_unknown_fields`, so a
//! misnamed field is silently dropped and falls back to its default — the same
//! silent-failure class as the "`*_max` inert, pinned at floor" bugs. This test
//! is the guard: `tests/fixtures/allparams.json` sets every field to a distinct
//! non-default value, and each assertion below fails loudly if a field is lost.
//!
//! The fixture is the shared TS↔Rust contract — vitest feeds the SAME file
//! through the panel's param builder, so a rename on either side breaks here.

use simlab::parameters::Parameters;

fn load() -> Parameters {
    let json = include_str!("../../fixtures/allparams.json");
    serde_json::from_str(json).expect("fixture must deserialize into Parameters")
}

#[test]
fn every_scalar_field_lands_non_default() {
    let p = load();
    let d = Parameters::default();
    assert_ne!(p.b2b_time, d.b2b_time, "b2b_time");
    assert_ne!(p.i2i_time, d.i2i_time, "i2i_time");
    assert_ne!(p.fail_rate, d.fail_rate, "fail_rate");
    assert_ne!(p.bpa_num, d.bpa_num, "bpa_num");
    assert_ne!(p.ipb_num, d.ipb_num, "ipb_num");
    assert_ne!(p.dist_balance, d.dist_balance, "dist_balance");
    assert_ne!(p.total_experiments, d.total_experiments, "total_experiments");
    assert_ne!(p.burstiness, d.burstiness, "burstiness");
    assert_ne!(p.cyclicality, d.cyclicality, "cyclicality");
    assert_ne!(p.peak_hour, d.peak_hour, "peak_hour");
    assert_ne!(p.open_hour, d.open_hour, "open_hour");
    assert_ne!(p.close_hour, d.close_hour, "close_hour");
    assert_ne!(p.downtime, d.downtime, "downtime");
    assert_ne!(p.storage_capacity, d.storage_capacity, "storage_capacity");
    assert_ne!(p.trash_probability, d.trash_probability, "trash_probability");
    assert_eq!(p.class_mix, [3.0, 1.0, 2.0, 0.0], "class_mix order/values");
}

#[test]
fn workload_range_fields_land() {
    let p = load();
    assert_eq!(p.samples_min, 2, "samples_min");
    assert_eq!(p.samples_max, 12, "samples_max");
    assert_eq!(p.steps_min, 3, "steps_min");
    assert_eq!(p.steps_max, 9, "steps_max");
}

#[test]
fn scheduler_and_optional_fields_land() {
    let p = load();
    assert_eq!(p.scheduler_type, "edf", "scheduler_type not dropped");
    assert_eq!((p.plan_objective.as_str(), p.plan_budget), ("makespan", 12.5), "the planner's settings");
    assert_eq!(p.sim_duration, Some(4320.0), "sim_duration Option");
    assert_eq!(p.day_batch, Some(600.0), "day_batch Option");
    assert!(
        p.samples_distribution.is_some(),
        "samples_distribution Option must be Some"
    );
    assert!(
        p.steps_distribution.is_some(),
        "steps_distribution Option must be Some"
    );
}

#[test]
fn stream_fields_land() {
    let p = load();
    assert_eq!((p.priority_min, p.priority_max), (1, 9), "priority");
    assert_eq!(
        (p.deadline_slack_min, p.deadline_slack_max),
        (30.0, 300.0),
        "deadline_slack"
    );
    assert_eq!((p.ticket_min, p.ticket_max), (5, 1000), "ticket");
    assert_eq!(p.periodic_experiments, 50, "periodic_experiments");
    assert_eq!(p.periodic_period, 180.0, "periodic_period");
    assert_eq!(p.periodic_period_max, 360.0, "periodic_period_max");
}

#[test]
fn node_type_ratios_array_lands_in_order() {
    let p = load();
    assert_eq!(
        p.node_type_ratios,
        [0.3, 0.3, 0.1, 0.3, 0.0, 0.0],
        "node_type_ratios order/values (the util lever); five shares read Single/Short as 0"
    );
}

/// Beta MUST parse as Beta, not silently match Uniform's `{min,max}` and discard
/// alpha/beta. A Beta(2,5) on [30,90] has mean 30 + (2/7)*60 ≈ 47.1; a flat
/// Uniform[30,90] would read 60. The gap is the gotcha guard.
#[test]
fn timing_distributions_parse_by_shape_not_field_overlap() {
    let p = load();
    let beta_mean = p.multi_long_time.mean();
    assert!(
        (beta_mean - 47.14).abs() < 1.0,
        "multi_long_time Beta(2,5) mean should be ~47.1, got {beta_mean} \
         (if ~60 it silently matched Uniform — the Beta-before-Uniform bug)"
    );
    // Normal mean = its `mean` param; proves the Full{normal} shape parsed.
    assert!(
        (p.single_short_time.mean() - 6.0).abs() < 0.01,
        "single_short_time Normal mean"
    );
    assert_eq!(p.storage_time.mean(), 4.0, "storage_time, apart from single_short_time");
}
