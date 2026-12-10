//! Cross-iteration aggregation for the scheduler comparison: who won how often,
//! and the mean of each scheduler's metrics. Split out of `compare.rs` (C7):
//! that file was 271 LOC against the 250 limit. Pure move, no behaviour change.

use super::super::metrics::aggregate_scheduler_metrics;
use super::super::types::{SchedulerComparison, SchedulerResult};

fn count_wins(comparisons: &[SchedulerComparison]) -> std::collections::HashMap<String, usize> {
    let mut win_counts = std::collections::HashMap::new();
    for comp in comparisons {
        let winner = comp
            .scheduler_results
            .iter()
            .max_by(|a, b| {
                a.execution_efficiency
                    .partial_cmp(&b.execution_efficiency)
                    .unwrap()
            })
            .unwrap();
        *win_counts.entry(winner.name.clone()).or_insert(0) += 1;
    }
    win_counts
}

fn calculate_efficiency_range(comparisons: &[SchedulerComparison], name: &str) -> (f64, f64, f64) {
    let mut effs: Vec<f64> = comparisons
        .iter()
        .filter_map(|c| c.scheduler_results.iter().find(|r| r.name == name))
        .map(|r| r.execution_efficiency)
        .collect();
    effs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let min = effs[0];
    let max = effs[effs.len() - 1];
    let mean = effs.iter().sum::<f64>() / effs.len() as f64;
    (min, mean, max)
}

fn print_win_distribution(
    comparisons: &[SchedulerComparison],
    win_counts: &std::collections::HashMap<String, usize>,
) {
    eprintln!("\n=== Win Frequency Distribution ===");
    let mut wins_sorted: Vec<_> = win_counts.iter().collect();
    wins_sorted.sort_by(|a, b| b.1.cmp(a.1));

    for (name, count) in wins_sorted.iter().take(5) {
        let pct = (**count as f64 / comparisons.len() as f64) * 100.0;
        let (min, mean, max) = calculate_efficiency_range(comparisons, name);
        eprintln!(
            "  {:<15} wins {:>3}/{} ({:>4.1}%)  efficiency: {:.1}% - {:.1}% - {:.1}% (min/mean/max)",
            name,
            count,
            comparisons.len(),
            pct,
            min,
            mean,
            max
        );
    }
    eprintln!();
}

pub(super) fn aggregate_comparisons(
    comparisons: &[SchedulerComparison],
    base_seed: u64,
) -> SchedulerComparison {
    let first = &comparisons[0];
    let scheduler_names: Vec<String> = first
        .scheduler_results
        .iter()
        .map(|r| r.name.clone())
        .collect();

    let win_counts = count_wins(comparisons);
    if comparisons.len() > 1 {
        print_win_distribution(comparisons, &win_counts);
    }

    let aggregated_results: Vec<SchedulerResult> = scheduler_names
        .iter()
        .map(|name| aggregate_scheduler_metrics(comparisons, name))
        .collect();

    SchedulerComparison {
        parameters: first.parameters.clone(),
        seed: base_seed,
        total_events: first.total_events,
        scheduler_results: aggregated_results,
    }
}

#[cfg(test)]
mod tests;
