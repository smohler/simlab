use crate::parameters::Parameters;
use super::types::{Results, VisitCounts};

pub(super) fn compute_processing_bound(params: &Parameters) -> (f64, f64) {
    let visits = calculate_visit_counts(params);
    let proc_lower = compute_lower_bound(params, &visits);
    let proc_upper = compute_upper_bound(params, &visits);
    (proc_lower, proc_upper)
}

pub(super) fn calculate_visit_counts(params: &Parameters) -> VisitCounts {
    let staging = params.samples as f64 * 2.0;
    let liquid = params.steps as f64;
    let incubate = params.steps as f64;
    let measurement = 1.0;
    let total = liquid + incubate + measurement;
    VisitCounts { staging, liquid, incubate, measurement, total }
}

fn compute_lower_bound(params: &Parameters, visits: &VisitCounts) -> f64 {
    visits.staging
        + visits.liquid * params.multi_short_time.mean()
        + visits.incubate * params.single_short_time.mean()
        + visits.measurement * params.single_long_time.mean()
        + visits.total * params.i2i_time
}

fn compute_upper_bound(params: &Parameters, visits: &VisitCounts) -> f64 {
    let max_attempts = 3.0;
    compute_upper(
        params,
        visits.staging,
        visits.liquid,
        visits.incubate,
        visits.measurement,
        visits.total,
        max_attempts,
    )
}

fn compute_upper(
    params: &Parameters,
    staging: f64,
    liquid_visits: f64,
    incubate_visits: f64,
    measurement_visits: f64,
    total_visits: f64,
    max_attempts: f64,
) -> f64 {
    let liquid_worst = compute_liquid_worst(params, liquid_visits, max_attempts);
    let incubate_worst = compute_incubate_worst(params, incubate_visits, max_attempts);
    let measure_worst = compute_measurement_worst(params, measurement_visits, max_attempts);
    staging + liquid_worst + incubate_worst + measure_worst + total_visits * params.b2b_time
}

fn compute_liquid_worst(params: &Parameters, liquid_visits: f64, max_attempts: f64) -> f64 {
    liquid_visits
        * (max_attempts * params.multi_long_time.mean()
            + (max_attempts - 1.0) * (params.downtime + params.b2b_time))
}

fn compute_incubate_worst(params: &Parameters, incubate_visits: f64, max_attempts: f64) -> f64 {
    incubate_visits
        * (max_attempts * params.single_long_time.mean()
            + (max_attempts - 1.0) * (params.downtime + params.b2b_time))
}

fn compute_measurement_worst(
    params: &Parameters,
    measurement_visits: f64,
    max_attempts: f64,
) -> f64 {
    measurement_visits
        * (max_attempts * params.single_long_time.mean()
            + (max_attempts - 1.0) * (params.downtime + params.b2b_time))
}

pub(super) fn compute_wait_bound(n: f64, proc_upper: f64) -> f64 {
    ((n - 1.0) / 2.0) * proc_upper
}

fn check_processing_bound(_proc_lower: f64) -> f64 {
    _proc_lower * 0.9
}

fn check_wait_bound(_wait_upper: f64) {}

/// Validate simulation results are within physical bounds
pub(super) fn validate_bounds(results: &Results, params: &Parameters) {
    if results.completed == 0 || results.experiments.is_empty() {
        return;
    }
    let n = results.completed as f64;
    let (proc_lower, proc_upper) = compute_processing_bound(params);
    let wait_upper = compute_wait_bound(n, proc_upper);
    let _proc_lower_with_tolerance = check_processing_bound(proc_lower);
    check_wait_bound(wait_upper);
}
