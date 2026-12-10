use super::types::*;
use super::constants::ALL_SCHEDULERS;
use super::compare::compare_schedulers_iterations;
use super::format::{find_best_scheduler, tied_suffix};
use crate::parameters::Parameters;


/// Storage capacities under test. Was `&[(usize, usize)]` carrying a second
/// `burst_size` element, which the demand generator has ignored since
/// `burst_size` was deprecated (`parameters/builder.rs` defaults it to 0) — so
/// that element varied nothing. Capacity is the only real axis here.
pub const BACKLOG_CAPACITIES: &[usize] = &[10, 25, 50, 100, 200];

fn print_backlog_header(verbose: bool) {
    if !verbose {
        return;
    }
    eprintln!("╔════════════════════════════════════════════════════════════════╗");
    eprintln!("║   BACKLOG STRESS ANALYSIS                                      ║");
    eprintln!("╚════════════════════════════════════════════════════════════════╝");
    eprintln!();
    eprintln!(
        "Testing {} schedulers across 5 storage capacities",
        ALL_SCHEDULERS.len()
    );
    eprintln!("  Capacities: 10, 25, 50, 100, 200");
    eprintln!();
}

/// As `run_backlog_analysis`, but averages `iterations` seeded runs per capacity.
pub fn run_backlog_analysis_iterations(
    base_params: &Parameters,
    seed: u64,
    verbose: bool,
    iterations: usize,
) -> Vec<(String, SchedulerComparison)> {
    print_backlog_header(verbose);
    BACKLOG_CAPACITIES
        .iter()
        .map(|&capacity| {
            let comparison =
                run_single_capacity(base_params, seed, capacity, verbose, iterations);
            (format!("cap-{}", capacity), comparison)
        })
        .collect()
}

fn run_single_capacity(
    base_params: &Parameters,
    seed: u64,
    capacity: usize,
    verbose: bool,
    iterations: usize,
) -> SchedulerComparison {
    let mut params = base_params.clone();
    params.storage_capacity = capacity;
    if verbose {
        eprintln!("→ Running capacity {}...", capacity);
    }
    compare_schedulers_iterations(&params, seed, false, iterations)
}

pub fn format_backlog_summary(scenarios: &[(String, SchedulerComparison)]) -> String {
    let mut output = String::new();
    append_backlog_header(&mut output);
    append_backlog_rows(&mut output, scenarios);
    output
}

fn append_backlog_header(output: &mut String) {
    output.push_str("\n=== Backlog Stress Analysis ===\n\n");
    output.push_str(&format!("{:<12} {:<15} {:>12} {:>12}\n", "Capacity", "Winner", "Efficiency", "Backlog"));
    output.push_str(&"-".repeat(55));
    output.push('\n');
}

fn append_backlog_rows(output: &mut String, scenarios: &[(String, SchedulerComparison)]) {
    for (label, comp) in scenarios {
        let best = find_best_scheduler(&comp.scheduler_results);
        output.push_str(&format!(
            "{:<12} {:<15} {:>11.1}% {:>11.1}{}\n",
            label, best.name, best.execution_efficiency, best.avg_backlog_time,
            tied_suffix(&comp.scheduler_results)
        ));
    }
}