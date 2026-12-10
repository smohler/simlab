//! Aggregate metric computation. Split out of `engine/runner.rs` (C7): that file
//! was 370 LOC against the 250 limit. Pure move — every metric formula (basic
//! counts, efficiency stats, facility utilization, average complexity) is
//! unchanged, only relocated.

use super::*;

pub(super) fn finalize_results(experiments: Vec<Outcome>, params: &Parameters, graph: &Graph, busy: &[f64]) -> Results {
    summarize(experiments, params, graph, busy)
}

fn compute_basic_metrics(experiments: &[Outcome]) -> (usize, usize, f64) {
    let total = experiments.len();
    let completed = total;
    let rerouted = experiments.iter().filter(|e| e.path.rerouted).count();
    let sum: f64 = experiments.iter().map(|e| e.path.total_time).sum();
    let avg_time = if completed > 0 {
        sum / completed as f64
    } else {
        0.0
    };
    (completed, rerouted, avg_time)
}

fn compute_efficiency_stats(experiments: &[Outcome]) -> (f64, f64, f64) {
    let completed = experiments.len();
    let idle_sum: f64 = compute_idle_sum(experiments);
    let backlog_sum: f64 = experiments.iter().map(|e| e.backlog_time).sum();
    let avg_idle_time = safe_average(idle_sum, completed);
    let avg_backlog_time = safe_average(backlog_sum, completed);
    let execution_efficiency = compute_execution_efficiency(experiments);
    (avg_idle_time, avg_backlog_time, execution_efficiency)
}

fn compute_idle_sum(experiments: &[Outcome]) -> f64 {
    experiments.iter().map(Outcome::idle_per_plate).sum()
}

fn safe_average(sum: f64, count: usize) -> f64 {
    if count > 0 { sum / count as f64 } else { 0.0 }
}

/// `execution_efficiency`, not `system_efficiency` — that is `Results::compute_system_efficiency`,
/// which combines this with utilization. Named for the wrong field until S-139, which is how a
/// metric got read as queueing-aware when `compute_dot_overhead` deducts queueing from both terms.
fn compute_execution_efficiency(experiments: &[Outcome]) -> f64 {
    let completed = experiments.len();
    if completed == 0 {
        return 0.0;
    }
    let overhead_sum: f64 = experiments.iter().map(compute_total_overhead).sum();
    let avg_overhead = overhead_sum / completed as f64;
    100.0 - avg_overhead
}

fn compute_total_overhead(outcome: &Outcome) -> f64 {
    outcome.path.overhead_pct
}

fn summarize(experiments: Vec<Outcome>, params: &Parameters, graph: &Graph, busy: &[f64]) -> Results {
    let mut metrics = compute_all_metrics(&experiments, graph, busy);
    let timeline = super::timeline::sample_timeline(graph, &experiments, metrics.sim_span);
    let failures = collect_failures(&experiments);
    let drift = super::drift::calendar_drift(graph, &experiments, &failures, busy);
    let (class_use, type_use) = std::mem::take(&mut metrics.split);
    let mut results = build_results_from_metrics(metrics, experiments, failures, params);
    results.timeline = timeline;
    (results.class_use, results.type_use) = (class_use, type_use);
    results.hours = params.hours();
    results.calendar_drift = drift;
    results
}

fn compute_all_metrics(experiments: &[Outcome], graph: &Graph, busy: &[f64]) -> MetricBundle {
    let (completed, rerouted, avg_time) = compute_basic_metrics(experiments);
    let (avg_idle_time, avg_backlog_time, execution_efficiency) = compute_efficiency_stats(experiments);
    let sim_span = compute_sim_span(experiments);
    let (facility_utilization, split) = utilization_split(graph, busy, experiments);
    let avg_complexity = compute_avg_complexity(experiments);
    MetricBundle { total: experiments.len(), completed, rerouted, avg_time, avg_idle_time,
        avg_backlog_time, execution_efficiency, facility_utilization, avg_complexity, sim_span,
        instruments: graph.nodes.len(), split }
}

/// `instruments` is the graph's node count. It was `bpa_num * ipb_num`, which is the same
/// number for a statistical facility and a wrong one for every other: `--simple`'s 5 nodes
/// reported 100, and a declared lab's benches need not be equal in size.
struct MetricBundle { total: usize, completed: usize, rerouted: usize, avg_time: f64,
    avg_idle_time: f64, avg_backlog_time: f64, execution_efficiency: f64,
    facility_utilization: f64, avg_complexity: f64, sim_span: f64, instruments: usize,
    split: Split }

/// The busy figure by class and by type.
type Split = (Vec<ClassUse>, Vec<TypeUse>);

fn split(graph: &Graph, node_busy: &[f64], span: f64) -> Split {
    (super::classuse::class_use(graph, node_busy, span), super::classuse::type_use(graph, node_busy, span))
}

fn build_results_from_metrics(m: MetricBundle, experiments: Vec<Outcome>, failures: Vec<Failure>,
    params: &Parameters) -> Results {
    build_results(m.total, m.completed, m.rerouted, m.avg_time, m.avg_idle_time, m.avg_backlog_time,
        m.execution_efficiency, m.facility_utilization, m.avg_complexity, m.sim_span, m.instruments, experiments, failures, params)
}

fn compute_sim_span(experiments: &[Outcome]) -> f64 {
    experiments.iter().map(|e| e.finish).fold(0.0_f64, f64::max)
}

/// Resource-centric occupancy over the active span, and its split by class and type. `busy` is
/// NOT the numerator: it holds next-free timestamps, so summing it measured recency, not work.
/// See `occupancy.rs` for the interval-union reconstruction that replaced it. The spans are
/// merged once, and every figure is read off that one result.
fn utilization_split(graph: &Graph, busy: &[f64], experiments: &[Outcome]) -> (f64, Split) {
    let first_arrival = experiments.iter().map(|e| e.arrival).fold(f64::INFINITY, f64::min);
    let last_finish = experiments.iter().map(|e| e.finish).fold(0.0_f64, f64::max);
    // Active span: first experiment arrival to last experiment finish
    let active_span = (last_finish - first_arrival).max(0.0);
    if busy.is_empty() || experiments.is_empty() || active_span <= 0.0 {
        return (0.0, split(graph, &vec![0.0; graph.nodes.len()], 1.0));
    }
    let per_node = super::occupancy::node_busy(graph, experiments);
    let utilization = super::occupancy::occupancy_of(&per_node, active_span);
    let total_available_time = busy.len() as f64 * active_span;
    debug_log_utilization(graph, utilization / 100.0 * total_available_time,
        first_arrival, last_finish, active_span, total_available_time);
    (utilization, split(graph, &per_node, active_span))
}

/// Native-only debug trace of utilization inputs (compiled out on WASM).
///
/// Opt-in via `SIMLAB_DEBUG`: this fires once per simulation run, so a
/// 30-scheduler x 9-scenario bench emitted 810 stderr lines that buried the
/// scenario headers — which are also `eprintln!`, hence a gate rather than a
/// redirect.
#[cfg(not(target_arch = "wasm32"))]
fn debug_log_utilization(graph: &Graph, busy_time: f64, first: f64, last: f64, span: f64, avail: f64) {
    if std::env::var_os("SIMLAB_DEBUG").is_none() {
        return;
    }
    eprintln!("[DEBUG] Total busy time: {:.1} min", busy_time);
    eprintln!("[DEBUG] Active span: {:.1} to {:.1} = {:.1} min", first, last, span);
    eprintln!("[DEBUG] Total available: {:.1} min ({} instruments × {:.1} min)",
              avail, graph.nodes.len(), span);
}

#[cfg(target_arch = "wasm32")]
fn debug_log_utilization(_graph: &Graph, _busy_time: f64, _first: f64, _last: f64, _span: f64, _avail: f64) {}

fn compute_avg_complexity(experiments: &[Outcome]) -> f64 {
    if experiments.is_empty() {
        return 0.0;
    }
    // `types::plan_visits`: the plan's own visits, without the Q3 parks (user ruling, slice 12).
    // `types::visits` counts every visit, parks included, and is the fleet's denominator.
    crate::engine::types::plan_visits(experiments) as f64 / experiments.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_yields_zero_metrics() {
        assert_eq!(compute_basic_metrics(&[]), (0, 0, 0.0));
        assert_eq!(compute_efficiency_stats(&[]), (0.0, 0.0, 0.0));
        assert_eq!(compute_sim_span(&[]), 0.0);
        assert_eq!(compute_avg_complexity(&[]), 0.0);
    }

    #[test]
    fn utilization_is_zero_without_busy_or_experiments() {
        let params = Parameters::default();
        let graph = Graph::simple(&params);
        assert_eq!(utilization_split(&graph, &[], &[]).0, 0.0);
        assert_eq!(utilization_split(&graph, &[1.0, 2.0], &[]).0, 0.0);
    }
}
