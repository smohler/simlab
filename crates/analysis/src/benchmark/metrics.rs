use crate::engine::Results;
use super::types::{EfficiencyDistribution, PerExperimentMetrics, SchedulerResult};

pub fn summarize_scheduler(name: &str, results: &Results) -> SchedulerResult {
    let reroute_rate = calculate_reroute_rate(results);
    let per_exp_metrics = compute_per_experiment_metrics(results);
    build_scheduler_result(name, results, reroute_rate, per_exp_metrics)
}

fn calculate_reroute_rate(results: &Results) -> f64 {
    if results.total > 0 {
        (results.rerouted as f64 / results.total as f64) * 100.0
    } else {
        0.0
    }
}

fn build_scheduler_result(
    name: &str,
    results: &Results,
    reroute_rate: f64,
    metrics: PerExperimentMetrics,
) -> SchedulerResult {
    SchedulerResult {
        name: name.to_string(),
        throughput: results.completed,
        avg_time: results.avg_time,
        avg_idle_time: results.avg_idle_time,
        avg_backlog_time: results.avg_backlog_time,
        execution_efficiency: metrics.mean_efficiency,
        facility_utilization: results.facility_utilization,
        reroute_rate,
        efficiency_distribution: Some(build_efficiency_distribution(&metrics)),
    }
}

fn build_efficiency_distribution(metrics: &PerExperimentMetrics) -> EfficiencyDistribution {
    EfficiencyDistribution {
        min: metrics.worst_efficiency,
        p5: metrics.p5,
        p25: metrics.p25,
        p50: metrics.p50,
        p75: metrics.p75,
        p95: metrics.p95,
        mean: metrics.mean_efficiency,
        variance: metrics.variance,
        bins: metrics.histogram.clone(),
    }
}

fn compute_per_experiment_metrics(results: &Results) -> PerExperimentMetrics {
    if results.experiments.is_empty() {
        return empty_metrics();
    }
    let mut efficiencies = calculate_efficiencies(results);
    efficiencies.sort_by(|a, b| a.partial_cmp(b).unwrap());
    build_metrics_from_efficiencies(&efficiencies)
}

fn empty_metrics() -> PerExperimentMetrics {
    PerExperimentMetrics {
        mean_efficiency: 0.0,
        worst_efficiency: 0.0,
        p5: 0.0,
        p25: 0.0,
        p50: 0.0,
        p75: 0.0,
        p95: 0.0,
        variance: 0.0,
        histogram: vec![0; 10],
    }
}

fn calculate_efficiencies(results: &Results) -> Vec<f64> {
    results
        .experiments
        .iter()
        .map(|outcome| {
            let total = outcome.finish - outcome.arrival;
            let idle = outcome.path.total_idle_time + outcome.backlog_time;
            if total > 0.0 {
                (((total - idle) / total) * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            }
        })
        .collect()
}

fn build_metrics_from_efficiencies(efficiencies: &[f64]) -> PerExperimentMetrics {
    let mean = efficiencies.iter().sum::<f64>() / efficiencies.len() as f64;
    let worst = efficiencies[0];
    let percentiles = calculate_percentiles(efficiencies);
    let variance = calculate_variance(efficiencies, mean);
    let histogram = collect_efficiency_histogram(efficiencies);
    PerExperimentMetrics {
        mean_efficiency: mean,
        worst_efficiency: worst,
        p5: percentiles.0,
        p25: percentiles.1,
        p50: percentiles.2,
        p75: percentiles.3,
        p95: percentiles.4,
        variance,
        histogram,
    }
}

fn calculate_percentiles(efficiencies: &[f64]) -> (f64, f64, f64, f64, f64) {
    let n = efficiencies.len();
    let idx = |pct: f64| ((n as f64 * pct) as usize).min(n - 1);
    (efficiencies[idx(0.05)], efficiencies[idx(0.25)], efficiencies[idx(0.50)], efficiencies[idx(0.75)], efficiencies[idx(0.95)])
}

fn calculate_variance(efficiencies: &[f64], mean: f64) -> f64 {
    efficiencies.iter().map(|e| (e - mean).powi(2)).sum::<f64>() / efficiencies.len() as f64
}

pub fn collect_efficiency_histogram(efficiencies: &[f64]) -> Vec<usize> {
    let mut bins = vec![0; 10];

    for &eff in efficiencies {
        let clamped = eff.clamp(0.0, 100.0);

        let bin_idx = if clamped >= 100.0 {
            9
        } else {
            (clamped / 10.0).floor() as usize
        };

        bins[bin_idx] += 1;
    }

    bins
}

pub fn aggregate_scheduler_metrics(
    comparisons: &[super::types::SchedulerComparison],
    name: &str,
) -> SchedulerResult {
    let metrics: Vec<&SchedulerResult> = comparisons
        .iter()
        .filter_map(|c| c.scheduler_results.iter().find(|r| r.name == name))
        .collect();

    let n = metrics.len() as f64;

    let efficiency_distribution = aggregate_efficiency_distributions(&metrics);

    SchedulerResult {
        name: name.to_string(),
        throughput: metrics.iter().map(|r| r.throughput).sum::<usize>() / metrics.len(),
        avg_time: metrics.iter().map(|r| r.avg_time).sum::<f64>() / n,
        avg_idle_time: metrics.iter().map(|r| r.avg_idle_time).sum::<f64>() / n,
        avg_backlog_time: metrics.iter().map(|r| r.avg_backlog_time).sum::<f64>() / n,
        execution_efficiency: metrics.iter().map(|r| r.execution_efficiency).sum::<f64>() / n,
        facility_utilization: metrics.iter().map(|r| r.facility_utilization).sum::<f64>() / n,
        reroute_rate: metrics.iter().map(|r| r.reroute_rate).sum::<f64>() / n,
        efficiency_distribution,
    }
}

fn aggregate_efficiency_distributions(
    metrics: &[&SchedulerResult],
) -> Option<EfficiencyDistribution> {
    let dists: Vec<_> = metrics
        .iter()
        .filter_map(|r| r.efficiency_distribution.as_ref())
        .collect();

    if dists.is_empty() {
        return None;
    }

    let n = dists.len() as f64;
    Some(EfficiencyDistribution {
        min: dists.iter().map(|d| d.min).sum::<f64>() / n,
        p5: dists.iter().map(|d| d.p5).sum::<f64>() / n,
        p25: dists.iter().map(|d| d.p25).sum::<f64>() / n,
        p50: dists.iter().map(|d| d.p50).sum::<f64>() / n,
        p75: dists.iter().map(|d| d.p75).sum::<f64>() / n,
        p95: dists.iter().map(|d| d.p95).sum::<f64>() / n,
        mean: dists.iter().map(|d| d.mean).sum::<f64>() / n,
        variance: dists.iter().map(|d| d.variance).sum::<f64>() / n,
        bins: aggregate_histogram_bins(&dists),
    })
}

fn aggregate_histogram_bins(dists: &[&EfficiencyDistribution]) -> Vec<usize> {
    if dists.is_empty() {
        return vec![0; 10];
    }

    let mut total_bins = [0; 10];
    for dist in dists {
        for (i, &count) in dist.bins.iter().enumerate() {
            total_bins[i] += count;
        }
    }

    total_bins.iter().map(|&sum| sum / dists.len()).collect()
}
