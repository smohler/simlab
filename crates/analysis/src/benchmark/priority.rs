use super::types::*;
use super::constants::{PRIORITY_DISTRIBUTIONS, ALL_SCHEDULERS};
use super::compare::compare_schedulers_iterations;
use super::histogram::format_efficiency_distribution;
use super::twod::print_top_bottom_schedulers;
use crate::parameters::Parameters;

fn build_priority_scenarios(
    base_params: &Parameters,
    seed: u64,
    verbose: bool,
    iterations: usize,
) -> Vec<(String, SchedulerComparison)> {
    let mut scenarios = Vec::new();
    for (scenario_num, &dist) in (1..).zip(PRIORITY_DISTRIBUTIONS.iter()) {
        let comp = run_single_priority_scenario(
            base_params,
            seed,
            dist,
            scenario_num,
            verbose,
            iterations,
        );
        scenarios.push((dist.0.to_string(), comp));
    }
    scenarios
}

pub fn run_priority_analysis_iterations(
    base_params: &Parameters,
    seed: u64,
    verbose: bool,
    iterations: usize,
) -> Vec<(String, SchedulerComparison)> {
    if verbose {
        print_priority_analysis_header();
        if iterations > 1 {
            eprintln!("Running {} iterations per distribution...\n", iterations);
        }
    }

    let scenarios = build_priority_scenarios(base_params, seed, verbose, iterations);

    if verbose {
        print_priority_footer();
    }
    scenarios
}

fn print_priority_analysis_header() {
    eprintln!("╔════════════════════════════════════════════════════════════════╗");
    eprintln!("║   PRIORITY DISTRIBUTION ANALYSIS                               ║");
    eprintln!("╚════════════════════════════════════════════════════════════════╝");
    eprintln!();
    eprintln!(
        "Testing {} schedulers across 3 priority distributions:",
        ALL_SCHEDULERS.len()
    );
    eprintln!("  • uniform:  priority [0-9]  (all priority levels, baseline)");
    eprintln!("  • burst:    priority [5-9]  (only high-priority experiments)");
    eprintln!("  • bimodal:  priority [0-4]  (only low-priority experiments)");
    eprintln!();
}

fn run_single_priority_scenario(
    base_params: &Parameters,
    seed: u64,
    dist: (&str, u8, u8),
    scenario_num: usize,
    verbose: bool,
    iterations: usize,
) -> SchedulerComparison {
    let (label, priority_min, priority_max) = dist;
    print_priority_header(verbose, scenario_num, label, priority_min, priority_max);
    let params = build_priority_params(base_params, priority_min, priority_max);
    let comparison = compare_schedulers_iterations(&params, seed, verbose, iterations);

    if verbose {
        // Print summary header with condition name
        println!("\n{} Priority Distribution Results:", label.to_uppercase());
        println!("{}", "=".repeat(94));

        // Print only top 3 and bottom 3 schedulers for brevity
        print_top_bottom_schedulers(&comparison);

        // Show efficiency distribution histogram
        let distribution = format_efficiency_distribution(&comparison);
        println!("{}", distribution);

        println!();
        print_priority_insights(label, &comparison);
    }
    comparison
}

fn print_priority_header(verbose: bool, scenario_num: usize, label: &str, priority_min: u8, priority_max: u8) {
    if verbose {
        eprintln!("╭────────────────────────────────────────────────────────────╮");
        eprintln!("│ SCENARIO {}: {} PRIORITY", scenario_num, label.to_uppercase());
        eprintln!("│ priority_min={}, priority_max={}", priority_min, priority_max);
        eprintln!("╰────────────────────────────────────────────────────────────╯");
        eprintln!();
    }
}

fn build_priority_params(base: &Parameters, priority_min: u8, priority_max: u8) -> Parameters {
    let mut params = base.clone();
    params.priority_min = priority_min;
    params.priority_max = priority_max;
    params
}

fn print_priority_insights(label: &str, comparison: &SchedulerComparison) {
    let (priority_results, agnostic_results) = classify_schedulers(comparison);
    if priority_results.is_empty() || agnostic_results.is_empty() {
        return;
    }
    print_priority_comparison(label, &priority_results, &agnostic_results);
}

fn classify_schedulers(
    comparison: &SchedulerComparison,
) -> (Vec<&SchedulerResult>, Vec<&SchedulerResult>) {
    let priority_aware: Vec<&str> =
        vec!["priority", "multilevel", "mlfq", "lottery", "stride", "cfs"];

    let mut priority_results = Vec::new();
    let mut agnostic_results = Vec::new();

    for result in &comparison.scheduler_results {
        if priority_aware.contains(&result.name.as_str()) {
            priority_results.push(result);
        } else {
            agnostic_results.push(result);
        }
    }

    (priority_results, agnostic_results)
}

fn print_priority_comparison(
    label: &str,
    priority_results: &[&SchedulerResult],
    agnostic_results: &[&SchedulerResult],
) {
    let priority_avg = average_efficiency(priority_results);
    let agnostic_avg = average_efficiency(agnostic_results);

    eprintln!("📊 Priority-Aware vs Priority-Agnostic ({}):", label);
    eprintln!("   Priority-aware avg efficiency: {:.1}%", priority_avg);
    eprintln!("   Priority-agnostic avg efficiency: {:.1}%", agnostic_avg);
    eprintln!(
        "   Gap: {:.1}% ({} advantage)",
        (priority_avg - agnostic_avg).abs(),
        if priority_avg > agnostic_avg {
            "priority-aware"
        } else {
            "priority-agnostic"
        }
    );
    eprintln!();
}

pub fn average_efficiency(results: &[&SchedulerResult]) -> f64 {
    if results.is_empty() {
        return 0.0;
    }
    let sum: f64 = results.iter().map(|r| r.execution_efficiency).sum();
    sum / results.len() as f64
}

fn print_priority_footer() {
    eprintln!();
    eprintln!("╔════════════════════════════════════════════════════════════════╗");
    eprintln!("║   PRIORITY ANALYSIS COMPLETE                                   ║");
    eprintln!("╚════════════════════════════════════════════════════════════════╝");
    eprintln!();
    eprintln!("Key Questions:");
    eprintln!("  1. Do priority-aware schedulers gain advantage with burst priorities?");
    eprintln!("  2. Is priority overhead worth it in uniform distributions?");
    eprintln!("  3. Which priority-agnostic schedulers remain competitive?");
    eprintln!();
}

