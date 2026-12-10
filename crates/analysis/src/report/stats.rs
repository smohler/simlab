//! Winner/loser selection and cross-scenario rank statistics. Split out of
//! the 322-LOC `report.rs` (C7). Pure move, no behaviour change.

use super::ScenarioReport;
use crate::benchmark::{SchedulerComparison, SchedulerResult};

pub(super) fn sort_by_efficiency(results: &[SchedulerResult]) -> Vec<&SchedulerResult> {
    let mut sorted: Vec<_> = results.iter().collect();
    sorted.sort_by(|a, b| b.execution_efficiency.partial_cmp(&a.execution_efficiency).unwrap());
    sorted
}

pub(super) fn winner(results: &[SchedulerResult]) -> &SchedulerResult {
    results
        .iter()
        .max_by(|a, b| {
            a.execution_efficiency
                .partial_cmp(&b.execution_efficiency)
                .unwrap()
        })
        .unwrap()
}

pub(super) fn loser(results: &[SchedulerResult]) -> &SchedulerResult {
    results
        .iter()
        .min_by(|a, b| {
            a.execution_efficiency
                .partial_cmp(&b.execution_efficiency)
                .unwrap()
        })
        .unwrap()
}

pub(super) fn compute_overall_winner(scenarios: &[ScenarioReport]) -> (String, f64, usize) {
    
    let (scheduler_effs, wins) = collect_scenario_stats(scenarios);
    let mean_effs = compute_mean_efficiencies(scheduler_effs);
    let (winner, mean_eff) = find_top_scheduler(&mean_effs);
    let win_count = *wins.get(&winner).unwrap_or(&0);
    (winner, mean_eff, win_count)
}

fn collect_scenario_stats(
    scenarios: &[ScenarioReport],
) -> (
    std::collections::HashMap<String, Vec<f64>>,
    std::collections::HashMap<String, usize>,
) {
    use std::collections::HashMap;
    let mut scheduler_effs: HashMap<String, Vec<f64>> = HashMap::new();
    let mut wins: HashMap<String, usize> = HashMap::new();
    for scenario in scenarios {
        *wins.entry(scenario.winner.clone()).or_insert(0) += 1;
        for (name, eff) in &scenario.all_results {
            scheduler_effs.entry(name.clone()).or_default().push(*eff);
        }
    }
    (scheduler_effs, wins)
}

fn compute_mean_efficiencies(
    scheduler_effs: std::collections::HashMap<String, Vec<f64>>,
) -> Vec<(String, f64)> {
    let mut mean_effs: Vec<(String, f64)> = scheduler_effs
        .into_iter()
        .map(|(name, effs)| (name, effs.iter().sum::<f64>() / effs.len() as f64))
        .collect();
    mean_effs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    mean_effs
}

fn find_top_scheduler(mean_effs: &[(String, f64)]) -> (String, f64) {
    mean_effs
        .first()
        .map(|(n, e)| (n.clone(), *e))
        .unwrap_or_else(|| ("none".to_string(), 0.0))
}

pub(super) fn compute_rank_variance(scenarios: &[(String, SchedulerComparison)]) -> f64 {
    let scheduler_ranks = collect_scheduler_ranks(scenarios);
    let variances = compute_rank_std_devs(&scheduler_ranks);
    variances.iter().sum::<f64>() / variances.len() as f64
}

fn collect_scheduler_ranks(
    scenarios: &[(String, SchedulerComparison)],
) -> std::collections::HashMap<String, Vec<usize>> {
    use std::collections::HashMap;
    let mut scheduler_ranks: HashMap<String, Vec<usize>> = HashMap::new();
    for (_name, comp) in scenarios {
        let sorted = sort_by_efficiency(&comp.scheduler_results);
        for (rank, result) in sorted.iter().enumerate() {
            scheduler_ranks
                .entry(result.name.clone())
                .or_default()
                .push(rank + 1);
        }
    }
    scheduler_ranks
}

fn compute_rank_std_devs(
    scheduler_ranks: &std::collections::HashMap<String, Vec<usize>>,
) -> Vec<f64> {
    scheduler_ranks
        .values()
        .map(|ranks| {
            let mean = ranks.iter().sum::<usize>() as f64 / ranks.len() as f64;
            let variance = ranks
                .iter()
                .map(|&r| (r as f64 - mean).powi(2))
                .sum::<f64>()
                / ranks.len() as f64;
            variance.sqrt()
        })
        .collect()
}

#[cfg(test)]
mod tests;
