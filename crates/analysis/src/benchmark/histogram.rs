use super::types::*;
use super::format::{find_best_scheduler, find_worst_scheduler};


/// Format efficiency distribution as histogram
pub fn format_efficiency_distribution(comparison: &SchedulerComparison) -> String {
    let mut output = String::new();
    append_histogram_header(&mut output);
    let top5 = find_top5_by_median(&comparison.scheduler_results);
    append_histograms(&mut output, &top5);

    output
}

fn append_histogram_header(output: &mut String) {
    output.push_str("\n=== Per-Experiment Efficiency Histogram ===\n\n");
    output.push_str(
        "Shows: Distribution of experiment efficiency (0% = all waiting, 100% = no waiting)\n\n",
    );
}

fn find_top5_by_median(results: &[SchedulerResult]) -> Vec<&SchedulerResult> {
    let mut with_dist: Vec<_> = results.iter().filter(|r| r.efficiency_distribution.is_some()).collect();
    with_dist.sort_by(|a, b| {
        let a_p50 = a.efficiency_distribution.as_ref().unwrap().p50;
        let b_p50 = b.efficiency_distribution.as_ref().unwrap().p50;
        b_p50.partial_cmp(&a_p50).unwrap()
    });
    with_dist.into_iter().take(5).collect()
}

fn append_histograms(output: &mut String, results: &[&SchedulerResult]) {
    for result in results {
        if let Some(dist) = &result.efficiency_distribution {
            output.push_str(&format!("\n{} (median: {:.1}%)\n", result.name, dist.p50));
            output.push_str(&create_histogram_bars(dist));
        }
    }
}

fn create_histogram_bars(dist: &EfficiencyDistribution) -> String {
    let mut output = String::new();
    let max_bar_width = 50;

    // Use actual bin counts from distribution
    let total_experiments: usize = dist.bins.iter().sum();
    if total_experiments == 0 {
        return output;
    }

    let max_count = *dist.bins.iter().max().unwrap_or(&1);

    for (i, &count) in dist.bins.iter().enumerate() {
        let label = format!("{:>3}-{:<3}%", i * 10, (i + 1) * 10);
        let pct = (count as f64 / total_experiments as f64) * 100.0;
        let bar_len = if max_count > 0 {
            (count as f64 / max_count as f64 * max_bar_width as f64) as usize
        } else {
            0
        };
        let bar = "█".repeat(bar_len);
        output.push_str(&format!("{} │{:<50} {:>5.1}%\n", label, bar, pct));
    }

    output
}

/// Format 2D analysis results as a summary table
pub fn format_2d_summary(scenarios: &[(String, SchedulerComparison)]) -> String {
    let mut output = String::new();
    append_2d_summary_header(&mut output);
    append_2d_summary_rows(&mut output, scenarios);
    output.push('\n');
    output.push_str(&generate_decision_tree(scenarios));

    output
}

fn append_2d_summary_header(output: &mut String) {
    output.push_str("\n=== 2D Failure Analysis Summary ===\n\n");
    output.push_str(&format!(
        "{:<35} {:<15} {:>12}   {:<15} {:>12}\n",
        "Scenario", "Winner", "Efficiency", "Loser", "Efficiency"
    ));
    output.push_str(&"-".repeat(95));
    output.push('\n');
}

fn append_2d_summary_rows(output: &mut String, scenarios: &[(String, SchedulerComparison)]) {
    for (name, comp) in scenarios {
        let best = find_best_scheduler(&comp.scheduler_results);
        let worst = find_worst_scheduler(&comp.scheduler_results);
        output.push_str(&format!(
            "{:<35} {:<15} {:>11.1}%   {:<15} {:>11.1}%\n",
            name, best.name, best.execution_efficiency, worst.name, worst.execution_efficiency
        ));
    }
}

fn get_best_scheduler(comp: &SchedulerComparison) -> (&str, f64) {
    let best = comp
        .scheduler_results
        .iter()
        .max_by(|a, b| {
            a.execution_efficiency
                .partial_cmp(&b.execution_efficiency)
                .unwrap()
        })
        .unwrap();
    (best.name.as_str(), best.execution_efficiency)
}

fn generate_decision_tree(scenarios: &[(String, SchedulerComparison)]) -> String {
    let mut output = String::new();
    output.push_str("=== Scheduler Selection Guide ===\n\n");
    output.push_str("Recommended scheduler by failure scenario:\n\n");
    let key_scenarios = find_key_scenarios(scenarios);
    append_scenario_recommendations(&mut output, &key_scenarios);
    output
}

struct KeyScenarios<'a> {
    normal: Option<&'a (String, SchedulerComparison)>,
    chaos: Option<&'a (String, SchedulerComparison)>,
    apocalypse: Option<&'a (String, SchedulerComparison)>,
}

fn find_key_scenarios(scenarios: &[(String, SchedulerComparison)]) -> KeyScenarios<'_> {
    KeyScenarios {
        normal: scenarios.iter().find(|(n, _)| n.contains("NORMAL")),
        chaos: scenarios.iter().find(|(n, _)| n.contains("CHAOS")),
        apocalypse: scenarios.iter().find(|(n, _)| n.contains("APOCALYPSE")),
    }
}

fn append_scenario_recommendations(output: &mut String, scenarios: &KeyScenarios) {
    if let Some((_, comp)) = scenarios.normal {
        let (sched, eff) = get_best_scheduler(comp);
        output.push_str("  • Normal operations (fail_rate ≤ 5%):\n");
        output.push_str(&format!("    → {} ({:.1}% efficiency)\n", sched, eff));
        output.push_str("    Use when: Low failure rate, quick recovery\n\n");
    }
    output.push_str("  • High-stress (fail_rate 10-30%):\n");
    output.push_str("    → fcfs or balanced (stable)\n\n");
    if let Some((_, comp)) = scenarios.chaos {
        let (sched, eff) = get_best_scheduler(comp);
        output.push_str("  • Chaos mode (fail_rate ~50%):\n");
        output.push_str(&format!("    → {} ({:.1}% efficiency)\n", sched, eff));
        output.push_str("    Use when: Frequent failures\n\n");
    }
    if let Some((_, comp)) = scenarios.apocalypse {
        let (sched, eff) = get_best_scheduler(comp);
        output.push_str("  • Apocalypse (fail_rate ≥ 50%, downtime ≥ 1000 min):\n");
        output.push_str(&format!("    → {} ({:.1}% efficiency)\n", sched, eff));
        output.push_str("    Use when: Extreme conditions\n\n");
    }
}

/// Format priority analysis results as a summary table
pub fn format_priority_summary(scenarios: &[(String, SchedulerComparison)]) -> String {
    let mut output = String::new();
    append_priority_summary_header(&mut output);
    append_priority_summary_rows(&mut output, scenarios);
    output
}

fn append_priority_summary_header(output: &mut String) {
    output.push_str("\n=== Priority Distribution Analysis Summary ===\n\n");
    output.push_str(&format!(
        "{:<25} {:<15} {:>12}   {:<15} {:>12}\n",
        "Distribution", "Winner", "Efficiency", "Loser", "Efficiency"
    ));
    output.push_str(&"-".repeat(85));
    output.push('\n');
}

fn append_priority_summary_rows(output: &mut String, scenarios: &[(String, SchedulerComparison)]) {
    for (name, comp) in scenarios {
        let best = find_best_scheduler(&comp.scheduler_results);
        let worst = find_worst_scheduler(&comp.scheduler_results);
        output.push_str(&format!(
            "{:<25} {:<15} {:>11.1}%   {:<15} {:>11.1}%\n",
            name, best.name, best.execution_efficiency, worst.name, worst.execution_efficiency
        ));
    }
}

