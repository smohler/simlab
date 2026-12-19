//! `Results` assembly and bounds validation. Split out of `engine/runner.rs`
//! (C7): that file was 370 LOC against the 250 limit. Pure move — the argument
//! order, the struct literal and the `validate_bounds` call are unchanged, only
//! relocated.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn build_results(
    total: usize,
    completed: usize,
    rerouted: usize,
    avg_time: f64,
    avg_idle_time: f64,
    avg_backlog_time: f64,
    execution_efficiency: f64,
    facility_utilization: f64,
    avg_complexity: f64,
    sim_span: f64,
    total_instruments: usize,
    experiments: Vec<Outcome>,
    failures: Vec<paths::Failure>,
    params: &Parameters,
) -> Results {
    let results = create_results_struct(
        total,
        completed,
        rerouted,
        avg_time,
        avg_idle_time,
        avg_backlog_time,
        execution_efficiency,
        facility_utilization,
        avg_complexity,
        sim_span,
        total_instruments,
        experiments,
        failures,
    );
    validate_bounds(&results, params);
    results
}

#[allow(clippy::too_many_arguments)]
fn create_results_struct(
    total: usize,
    completed: usize,
    rerouted: usize,
    avg_time: f64,
    avg_idle_time: f64,
    avg_backlog_time: f64,
    execution_efficiency: f64,
    facility_utilization: f64,
    avg_complexity: f64,
    sim_span: f64,
    total_instruments: usize,
    experiments: Vec<Outcome>,
    failures: Vec<paths::Failure>,
) -> Results {
    let system_efficiency =
        Results::compute_system_efficiency(execution_efficiency, facility_utilization);
    Results {
        total, completed, rerouted, avg_time, avg_idle_time, avg_backlog_time, avg_result_time: avg_time + avg_backlog_time, makespan: None, plan: None,
        execution_efficiency, facility_utilization, system_efficiency, avg_complexity,
        sim_span, total_instruments, experiments, failures, timeline: Vec::new(),
        calendar_drift: None, inputs: Vec::new(), time_sensitive: Default::default(), abandoned: 0, expired: 0, breakdowns: Vec::new(), operators: None, carriers: None, cancelled: 0, warmup: 0.0, batch_fill: Vec::new(),
        deadlines: Default::default(), class_use: Vec::new(), type_use: Vec::new(), by_experiment: Vec::new(), by_step: Vec::new(), hours: Default::default(),
    }
}

pub(super) fn collect_failures(experiments: &[Outcome]) -> Vec<paths::Failure> {
    let mut all: Vec<paths::Failure> = experiments
        .iter()
        .flat_map(|o| o.path.failures.iter().cloned())
        .collect();
    all.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap());
    all
}

