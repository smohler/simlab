use crate::engine;
use crate::graph::Graph;
use crate::parameters::Parameters;
use crate::scheduler;

#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;

use super::constants::ALL_SCHEDULERS;
use super::metrics::summarize_scheduler;
use super::types::{SchedulerComparison, SchedulerResult};

mod aggregate;

use aggregate::aggregate_comparisons;

/// Experiments per benchmark run when no limit is threaded in. Matches the
/// `--bench-experiments` clap default; `0` means "no limit".
pub const DEFAULT_BENCH_EXPERIMENTS: usize = 200;

pub fn compare_schedulers(params: &Parameters, seed: u64, verbose: bool) -> SchedulerComparison {
    compare_schedulers_iterations(params, seed, verbose, 1)
}

pub fn compare_schedulers_iterations(
    params: &Parameters,
    base_seed: u64,
    verbose: bool,
    iterations: usize,
) -> SchedulerComparison {
    compare_schedulers_iterations_with_limit(
        params, base_seed, verbose, iterations, DEFAULT_BENCH_EXPERIMENTS,
    )
}

/// As `compare_schedulers_iterations`, but caps each iteration at
/// `experiment_limit` demand events (`0` = the full generated week).
pub fn compare_schedulers_iterations_with_limit(
    params: &Parameters,
    base_seed: u64,
    verbose: bool,
    iterations: usize,
    experiment_limit: usize,
) -> SchedulerComparison {
    if iterations == 1 {
        return run_single_comparison_with_limit(params, base_seed, verbose, experiment_limit);
    }

    if verbose {
        eprintln!(
            "Running {} iterations to find consistent winner...\n",
            iterations
        );
    }

    let mut all_comparisons = Vec::new();
    for i in 0..iterations {
        let seed = hash_seed_iteration(base_seed, i);

        eprint!("\r[{}/{}] Running iteration... ", i + 1, iterations);
        use std::io::Write;
        std::io::stderr().flush().ok();

        let comparison = run_single_comparison_with_limit(params, seed, false, experiment_limit);
        all_comparisons.push(comparison);
    }
    eprintln!("\r[{}/{}] Complete!           ", iterations, iterations);

    aggregate_comparisons(&all_comparisons, base_seed)
}

fn run_single_comparison_with_limit(
    params: &Parameters,
    seed: u64,
    verbose: bool,
    experiment_limit: usize,
) -> SchedulerComparison {
    let graph = Graph::build(params);
    let all_events = crate::demand::generate(params, seed);

    let events = if experiment_limit == 0 {
        all_events
    } else {
        take_first_n_events(&all_events, experiment_limit)
    };

    if verbose {
        print_benchmark_header(&events);
    }
    let scheduler_results = run_all_schedulers(&graph, params, &events, seed, verbose);
    build_comparison(params, seed, &events, scheduler_results)
}

fn hash_seed_iteration(base_seed: u64, iteration: usize) -> u64 {
    let mut seed = base_seed.wrapping_mul(1103515245).wrapping_add(12345);
    seed = seed.wrapping_add(iteration as u64 * 2654435761);
    seed ^= seed >> 33;
    seed = seed.wrapping_mul(0xff51afd7ed558ccd);
    seed ^= seed >> 33;
    seed
}


fn take_first_n_events(
    events: &[crate::demand::DemandEvent],
    n: usize,
) -> Vec<crate::demand::DemandEvent> {
    events.iter().take(n).cloned().collect()
}

fn print_benchmark_header(events: &[crate::demand::DemandEvent]) {
    eprintln!(
        "Running {} schedulers on {} experiments...\n",
        ALL_SCHEDULERS.len(),
        events.len()
    );
}

fn run_all_schedulers(
    graph: &Graph,
    params: &Parameters,
    events: &[crate::demand::DemandEvent],
    seed: u64,
    verbose: bool,
) -> Vec<SchedulerResult> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        ALL_SCHEDULERS
            .par_iter()
            .enumerate()
            .map(|(i, name)| test_single_scheduler(i, name, graph, params, events, seed, verbose))
            .collect()
    }

    #[cfg(target_arch = "wasm32")]
    {
        ALL_SCHEDULERS
            .iter()
            .enumerate()
            .map(|(i, name)| test_single_scheduler(i, name, graph, params, events, seed, verbose))
            .collect()
    }
}

fn test_single_scheduler(
    index: usize,
    name: &str,
    graph: &Graph,
    params: &Parameters,
    events: &[crate::demand::DemandEvent],
    seed: u64,
    verbose: bool,
) -> SchedulerResult {
    print_test_header(verbose, index, name);
    // The run is handed `selected`, not the base params: `Results.inputs` names the rule in
    // `params.scheduler_type`, so each row must say what ITS rule was supplied.
    let selected = Parameters { scheduler_type: name.to_string(), ..params.clone() };
    let own = own_demand(&selected, seed, events.len());
    let results = run_scheduler_test(name, graph, &selected, &own, seed, verbose);
    summarize_scheduler(name, &results)
}

/// S-151: each scheduler gets demand generated with ITSELF selected, so the streams it ranks
/// on are live. Arrival times and complexity are invariant to the stream settings (each stream
/// draws from its own salt), so all 30 still face the same facility load — only the extra
/// fields differ, which is what makes the comparison a comparison.
fn own_demand(selected: &Parameters, seed: u64, limit: usize) -> Vec<crate::demand::DemandEvent> {
    let events = crate::demand::generate(selected, seed);
    if events.len() <= limit { events } else { take_first_n_events(&events, limit) }
}

fn print_test_header(verbose: bool, index: usize, name: &str) {
    if verbose {
        eprint!("[{}/{}] Testing {} scheduler... ", index + 1, ALL_SCHEDULERS.len(), name);
    }
}

fn run_scheduler_test(
    name: &str,
    graph: &Graph,
    params: &Parameters,
    events: &[crate::demand::DemandEvent],
    seed: u64,
    #[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
    verbose: bool,
) -> crate::engine::Results {
    #[cfg(not(target_arch = "wasm32"))]
    let start = std::time::Instant::now();
    let sched = scheduler::from_name(name);
    let results = engine::run(graph, params, events, seed, &*sched);
    #[cfg(not(target_arch = "wasm32"))]
    print_test_timing(verbose, start.elapsed());
    results
}

#[cfg(not(target_arch = "wasm32"))]
fn print_test_timing(verbose: bool, elapsed: std::time::Duration) {
    if verbose {
        if elapsed.as_secs() > 10 {
            eprintln!("SLOW ({:.2?}) ⚠", elapsed);
        } else {
            eprintln!("done ({:.2?})", elapsed);
        }
    }
}

fn build_comparison(
    params: &Parameters,
    seed: u64,
    events: &[crate::demand::DemandEvent],
    scheduler_results: Vec<SchedulerResult>,
) -> SchedulerComparison {
    SchedulerComparison {
        parameters: params.clone(),
        seed,
        total_events: events.len(),
        scheduler_results,
    }
}
