use super::types::*;
use super::constants::{TRANSIT_RATIOS, ALL_SCHEDULERS};
use super::compare::compare_schedulers_iterations;
use super::format::{find_best_scheduler, tied_suffix};
use crate::parameters::Parameters;

/// As `run_transit_analysis`, but averages `iterations` seeded runs per ratio.
pub fn run_transit_analysis_iterations(
    base_params: &Parameters,
    seed: u64,
    verbose: bool,
    iterations: usize,
) -> Vec<(String, SchedulerComparison)> {
    print_transit_header(verbose);
    TRANSIT_RATIOS
        .iter()
        .map(|&(label, b2b, i2i)| {
            let ratio = (label, b2b, i2i);
            let comparison = run_single_ratio(base_params, seed, ratio, verbose, iterations);
            (label.to_string(), comparison)
        })
        .collect()
}

fn run_single_ratio(
    base_params: &Parameters,
    seed: u64,
    ratio: (&str, f64, f64),
    verbose: bool,
    iterations: usize,
) -> SchedulerComparison {
    let (label, b2b, i2i) = ratio;
    let mut params = base_params.clone();
    params.b2b_time = b2b;
    params.i2i_time = i2i;
    if verbose {
        eprintln!("→ Running ratio {} (b2b={}, i2i={})...", label, b2b, i2i);
    }
    compare_schedulers_iterations(&params, seed, false, iterations)
}

pub fn format_transit_summary(scenarios: &[(String, SchedulerComparison)]) -> String {
    let mut output = String::new();
    append_transit_header(&mut output);
    append_transit_rows(&mut output, scenarios);
    output
}

fn append_transit_header(output: &mut String) {
    output.push_str("\n=== Transit Sensitivity Analysis ===\n\n");
    output.push_str(&format!("{:<10} {:<15} {:>12}\n", "Ratio", "Winner", "Efficiency"));
    output.push_str(&"-".repeat(40));
    output.push('\n');
}

fn append_transit_rows(output: &mut String, scenarios: &[(String, SchedulerComparison)]) {
    for (ratio, comp) in scenarios {
        let best = find_best_scheduler(&comp.scheduler_results);
        output.push_str(&format!(
            "{:<10} {:<15} {:>11.1}%{}\n",
            ratio, best.name, best.execution_efficiency,
            tied_suffix(&comp.scheduler_results)
        ));
    }
}

fn print_transit_header(verbose: bool) {
    if !verbose {
        return;
    }
    eprintln!("╔════════════════════════════════════════════════════════════════╗");
    eprintln!("║   TRANSIT SENSITIVITY ANALYSIS                                 ║");
    eprintln!("╚════════════════════════════════════════════════════════════════╝");
    eprintln!();
    eprintln!(
        "Testing {} schedulers across 5 transit-cost ratios",
        ALL_SCHEDULERS.len()
    );
    eprintln!("  b2b_time / i2i_time: 2:1, 4:1, 8:1, 16:1, 32:1");
    eprintln!();
}
