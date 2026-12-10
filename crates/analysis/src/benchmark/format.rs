use super::types::*;
use crate::parameters::Parameters;
use super::histogram::format_efficiency_distribution;

mod selection;

pub(crate) use selection::{
    find_best_scheduler, find_worst_scheduler, tied_suffix,
};
use selection::{count_tied_efficiency, find_best_by, find_worst_by};

/// Format comparison as a table for CLI output
pub fn format_table(comparison: &SchedulerComparison) -> String {
    let mut output = String::new();
    output.push_str(&format_header(comparison));
    output.push_str(&format_column_headers());
    for result in &comparison.scheduler_results {
        output.push_str(&format_row(result));
    }
    output.push('\n');
    output.push_str(&format_summary(comparison));
    output.push('\n');
    output.push_str(&format_efficiency_distribution(comparison));
    output
}

fn format_header(comparison: &SchedulerComparison) -> String {
    let mut output = String::new();
    output.push_str("\n=== Scheduler Benchmark ===\n");
    output.push_str(&format_params(&comparison.parameters));
    output.push_str(&format_metadata(comparison.total_events, comparison.seed));
    output
}

fn format_params(params: &Parameters) -> String {
    format!(
        "Parameters: {} benches, {} inst/bench, dist_balance={:.2}\nComplexity: samples=[{}-{}], steps=[{}-{}]\n",
        params.bpa_num,
        params.ipb_num,
        params.dist_balance,
        params.samples_min,
        params.samples_max,
        params.steps_min,
        params.steps_max,
    )
}

fn format_metadata(total_events: usize, seed: u64) -> String {
    format!("Total experiments: {}, seed: {}\n\n", total_events, seed)
}

fn format_column_headers() -> String {
    let mut output = String::new();
    output.push_str(&format!(
        "{:<15} {:>10} {:>12} {:>12} {:>12} {:>10} {:>10}\n",
        "Scheduler", "Throughput", "Avg Time", "Idle Time", "Backlog", "Efficiency", "Reroute%"
    ));
    output.push_str(&"-".repeat(90));
    output.push('\n');
    output
}

fn format_row(result: &SchedulerResult) -> String {
    format!(
        "{:<15} {:>10} {:>12.1} {:>12.1} {:>12.1} {:>9.1}% {:>9.1}%\n",
        result.name,
        result.throughput,
        result.avg_time,
        result.avg_idle_time,
        result.avg_backlog_time,
        result.execution_efficiency,
        result.reroute_rate,
    )
}

fn format_summary(comparison: &SchedulerComparison) -> String {
    let mut output = String::new();
    output.push_str("=== Performance Summary ===\n\n");
    let extremes = find_performance_extremes(&comparison.scheduler_results);
    append_best_metrics(&mut output, &extremes);
    append_worst_metrics(&mut output, &extremes);
    output.push('\n');
    // Add final comparison table
    output.push_str(&format_final_comparison(
        extremes.best_efficiency,
        extremes.worst_efficiency,
        extremes.best_avg_time,
        extremes.worst_avg_time,
    ));

    output
}

fn format_final_comparison(
    best_eff: &SchedulerResult,
    worst_eff: &SchedulerResult,
    best_time: &SchedulerResult,
    worst_time: &SchedulerResult,
) -> String {
    let mut output = String::new();
    append_comparison_header(&mut output);
    append_best_performers(&mut output, best_eff, best_time);
    append_separator(&mut output);
    append_worst_performers(&mut output, worst_eff, worst_time);
    output.push_str(&"=".repeat(94));
    output.push('\n');
    output
}

fn append_comparison_header(output: &mut String) {
    output.push_str(&"=".repeat(94));
    output.push('\n');
    output.push_str("FINAL COMPARISON\n");
    output.push_str(&"-".repeat(94));
    output.push('\n');
    output.push_str(&format!(
        "{:<15} {:>10} {:>12} {:>12} {:>12} {:>10} {:>10} {}\n",
        "Scheduler", "Throughput", "Avg Time", "Idle Time", "Backlog", "Efficiency", "Reroute%", ""
    ));
    output.push_str(&"-".repeat(94));
    output.push('\n');
}

fn append_best_performers(output: &mut String, best_eff: &SchedulerResult, best_time: &SchedulerResult) {
    append_scheduler_row(output, best_eff, "🏆");
    if best_time.name != best_eff.name {
        append_scheduler_row(output, best_time, "⚡");
    }
}

fn append_separator(output: &mut String) {
    output.push_str(&"-".repeat(94));
    output.push('\n');
}

fn append_worst_performers(output: &mut String, worst_eff: &SchedulerResult, worst_time: &SchedulerResult) {
    append_scheduler_row(output, worst_eff, "📉");
    if worst_time.name != worst_eff.name {
        append_scheduler_row(output, worst_time, "🐌");
    }
}

struct PerformanceExtremes<'a> {
    best_efficiency: &'a SchedulerResult,
    worst_efficiency: &'a SchedulerResult,
    best_avg_time: &'a SchedulerResult,
    worst_avg_time: &'a SchedulerResult,
    best_idle: &'a SchedulerResult,
    worst_idle: &'a SchedulerResult,
    tied_count: usize,
}

fn find_performance_extremes(results: &[SchedulerResult]) -> PerformanceExtremes<'_> {
    // Tie-broken on lowest name, so the printed winner beside `[+N tied]` does
    // not depend on `ALL_SCHEDULERS` order. The avg_time/idle picks below keep
    // plain `find_best_by` — this task only concerns the efficiency winner.
    let best_efficiency = find_best_scheduler(results);
    let worst_efficiency = find_worst_by(results, |r| r.execution_efficiency);
    let tied_count = count_tied_efficiency(results, best_efficiency.execution_efficiency);
    PerformanceExtremes {
        best_efficiency,
        worst_efficiency,
        best_avg_time: find_best_by(results, |r| -r.avg_time),
        worst_avg_time: find_worst_by(results, |r| -r.avg_time),
        best_idle: find_best_by(results, |r| -r.avg_idle_time),
        worst_idle: find_worst_by(results, |r| -r.avg_idle_time),
        tied_count,
    }
}

fn append_best_metrics(output: &mut String, extremes: &PerformanceExtremes) {
    output.push_str(&format!("🏆 Best Efficiency:    {} ({:.1}%)", extremes.best_efficiency.name, extremes.best_efficiency.execution_efficiency));
    if extremes.tied_count > 1 {
        output.push_str(&format!(" [+{} tied]", extremes.tied_count - 1));
    }
    output.push('\n');
    output.push_str(&format!("⚡ Fastest Avg Time:   {} ({:.1} min)\n", extremes.best_avg_time.name, extremes.best_avg_time.avg_time));
    output.push_str(&format!("💤 Lowest Idle Time:   {} ({:.1} min)\n", extremes.best_idle.name, extremes.best_idle.avg_idle_time));
    output.push('\n');
}

fn append_worst_metrics(output: &mut String, extremes: &PerformanceExtremes) {
    output.push_str(&format!("📉 Worst Efficiency:   {} ({:.1}%)\n", extremes.worst_efficiency.name, extremes.worst_efficiency.execution_efficiency));
    output.push_str(&format!("🐌 Slowest Avg Time:   {} ({:.1} min)\n", extremes.worst_avg_time.name, extremes.worst_avg_time.avg_time));
    output.push_str(&format!("😴 Highest Idle Time:  {} ({:.1} min)\n", extremes.worst_idle.name, extremes.worst_idle.avg_idle_time));
}

fn append_scheduler_row(output: &mut String, result: &SchedulerResult, icon: &str) {
    output.push_str(&format!(
        "{:<15} {:>10} {:>12.1} {:>12.1} {:>12.1} {:>9.1}% {:>9.1}% {}\n",
        result.name,
        result.throughput,
        result.avg_time,
        result.avg_idle_time,
        result.avg_backlog_time,
        result.execution_efficiency,
        result.reroute_rate,
        icon
    ));
}
