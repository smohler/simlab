use super::types::*;
use super::constants::{FAIL_RATES, DOWNTIMES, ALL_SCHEDULERS};
use super::compare::compare_schedulers_iterations;
use super::histogram::format_efficiency_distribution;
use crate::parameters::Parameters;

mod labels;

pub use labels::scenario_label;

fn build_2d_scenarios(
    base_params: &Parameters,
    seed: u64,
    verbose: bool,
    iterations: usize,
) -> Vec<(String, SchedulerComparison)> {
    let mut scenarios = Vec::new();
    let mut scenario_num = 1;

    for &fail_rate in FAIL_RATES {
        for &downtime in DOWNTIMES {
            let comp = run_single_2d_scenario(
                base_params,
                seed,
                fail_rate,
                downtime,
                scenario_num,
                verbose,
                iterations,
            );
            scenarios.push((scenario_label(fail_rate, downtime).to_string(), comp));
            scenario_num += 1;
        }
    }
    scenarios
}

pub fn run_2d_analysis_iterations(
    base_params: &Parameters,
    seed: u64,
    verbose: bool,
    iterations: usize,
) -> Vec<(String, SchedulerComparison)> {
    if verbose {
        print_2d_header();
        if iterations > 1 {
            eprintln!("Running {} iterations per scenario...\n", iterations);
        }
    }

    let scenarios = build_2d_scenarios(base_params, seed, verbose, iterations);

    if verbose {
        print_2d_footer();
    }
    scenarios
}

fn print_2d_header() {
    print_2d_title();
    print_2d_description();
    print_2d_matrix_diagram();
}

fn print_2d_title() {
    eprintln!("╔════════════════════════════════════════════════════════════════╗");
    eprintln!("║   2D FAILURE ANALYSIS: PROBABILITY × DURATION                  ║");
    eprintln!("╚════════════════════════════════════════════════════════════════╝");
    eprintln!();
}

fn print_2d_description() {
    eprintln!("Testing {} schedulers across 9 scenarios:", ALL_SCHEDULERS.len());
    eprintln!("  • fail_rate: 2%, 10%, 50%");
    eprintln!("  • downtime: 30, 300, 3000 minutes");
    eprintln!();
}

fn print_2d_matrix_diagram() {
    eprintln!("                    DOWNTIME");
    eprintln!("              30 min   300 min   3000 min");
    eprintln!("            ┌────────┬─────────┬─────────┐");
    eprintln!("F     2%    │ NORMAL │  LONG   │ EXTREME │");
    eprintln!("A           │        │  DOWN   │  DOWN   │");
    eprintln!("I           ├────────┼─────────┼─────────┤");
    eprintln!("L     10%   │FREQUENT│ HIGH    │CRITICAL │");
    eprintln!("            │ BRIEF  │ IMPACT  │         │");
    eprintln!("_           ├────────┼─────────┼─────────┤");
    eprintln!("R     50%   │ CHAOS  │DISASTER │APOCALYP.│");
    eprintln!("A           │        │         │         │");
    eprintln!("T           └────────┴─────────┴─────────┘");
    eprintln!("E");
    eprintln!();
}

fn run_single_2d_scenario(
    base_params: &Parameters,
    seed: u64,
    fail_rate: f64,
    downtime: f64,
    scenario_num: usize,
    verbose: bool,
    iterations: usize,
) -> SchedulerComparison {
    let label = scenario_label(fail_rate, downtime);
    print_scenario_header(verbose, scenario_num, label, fail_rate, downtime);
    let params = build_scenario_params(base_params, fail_rate, downtime);
    let comparison = compare_schedulers_iterations(&params, seed, verbose, iterations);

    if verbose {
        // Print summary header with condition name
        println!("\n{} Condition Results:", label);
        println!("{}", "=".repeat(94));

        // Print only top 5 and bottom 5 schedulers for brevity
        print_top_bottom_schedulers(&comparison);

        // Show efficiency distribution histogram
        let distribution = format_efficiency_distribution(&comparison);
        println!("{}", distribution);

        println!();
    }
    comparison
}

fn print_scenario_header(
    verbose: bool,
    scenario_num: usize,
    label: &str,
    fail_rate: f64,
    downtime: f64,
) {
    if verbose {
        eprintln!("╭────────────────────────────────────────────────────────────╮");
        eprintln!("│ SCENARIO {}: {}", scenario_num, label);
        eprintln!("│ fail_rate={:.2} ({:.2}%), downtime={:.0} min", fail_rate, fail_rate * 100.0, downtime);
        eprintln!("╰────────────────────────────────────────────────────────────╯");
        eprintln!();
    }
}

fn build_scenario_params(base: &Parameters, fail_rate: f64, downtime: f64) -> Parameters {
    let mut params = base.clone();
    params.fail_rate = fail_rate;
    params.downtime = downtime;
    params
}

fn print_scheduler_row(result: &SchedulerResult, marker: &str) {
    println!(
        "{:<15} {:>10} {:>12.1} {:>12.1} {:>12.1} {:>9.1}% {:>9.1}%{}",
        result.name,
        result.throughput,
        result.avg_time,
        result.avg_idle_time,
        result.avg_backlog_time,
        result.execution_efficiency,
        result.reroute_rate,
        marker
    );
}

fn print_top_schedulers(sorted: &[SchedulerResult]) {
    let mut top3 = sorted.iter().take(3);
    if let Some(first) = top3.next() {
        print_scheduler_row(first, " 🏆");
    }
    for result in top3 {
        print_scheduler_row(result, "");
    }
}

fn print_bottom_schedulers(sorted: &[SchedulerResult]) {
    let bottom3: Vec<_> = sorted.iter().rev().take(3).collect();
    for result in bottom3.iter().rev().take(2) {
        print_scheduler_row(result, "");
    }
    if let Some(last) = bottom3.last() {
        print_scheduler_row(last, " 📉");
    }
}

pub(crate) fn print_top_bottom_schedulers(comparison: &SchedulerComparison) {
    let mut sorted = comparison.scheduler_results.clone();
    sorted.sort_by(|a, b| {
        b.execution_efficiency
            .partial_cmp(&a.execution_efficiency)
            .unwrap()
    });

    println!(
        "{:<15} {:>10} {:>12} {:>12} {:>12} {:>10} {:>10}",
        "Scheduler", "Throughput", "Avg Time", "Idle Time", "Backlog", "Efficiency", "Reroute%"
    );
    println!("{}", "-".repeat(94));
    print_top_schedulers(&sorted);
    println!("{}", "-".repeat(94));
    print_bottom_schedulers(&sorted);
}

fn print_2d_footer() {
    eprintln!();
    eprintln!("╔════════════════════════════════════════════════════════════════╗");
    eprintln!("║   ANALYSIS COMPLETE                                            ║");
    eprintln!("╚════════════════════════════════════════════════════════════════╝");
    eprintln!();
    eprintln!("Look for:");
    eprintln!("  1. Which dimension matters more: probability or duration?");
    eprintln!("  2. At what point do non-timing schedulers catch up?");
    eprintln!("  3. Is there a phase transition where scheduler rankings flip?");
    eprintln!();
}
