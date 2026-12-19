use simlab::{benchmark, parameters};
use std::path::PathBuf;

/// `sized` is true when `--facility-size` was given: the flag then wins and
/// `quick` keeps only its samples/steps simplification. Absent the flag, `quick`
/// forces Small — that is what the mode means.
pub fn run_quick(
    params: &parameters::Parameters,
    seed: u64,
    verbose: bool,
    experiments: usize,
    sized: bool,
) {
    let quick_params = build_quick_params(params, sized);
    crate::cli::classes::require(&quick_params);
    print_header(verbose, &quick_params, experiments);
    execute_quick(&quick_params, seed, verbose, experiments);
}

fn build_quick_params(params: &parameters::Parameters, sized: bool) -> parameters::Parameters {
    let mut quick_params = params.clone();
    if !sized {
        apply_small_facility(&mut quick_params);
    }
    quick_params.samples_min = 2;
    quick_params.samples_max = 2;
    quick_params.steps_min = 2;
    quick_params.steps_max = 2;
    quick_params
}

fn apply_small_facility(params: &mut parameters::Parameters) {
    use simlab::parameters::FacilitySize;
    params.bpa_num = FacilitySize::Small.bpa_num();
    params.ipb_num = FacilitySize::Small.ipb_num();
    params.storage_capacity = FacilitySize::Small.storage_capacity();
}

fn print_header(verbose: bool, params: &parameters::Parameters, experiments: usize) {
    if verbose {
        println!(
            "Running QUICK benchmark ({}×{} = {} instruments, {} experiments)...\n",
            params.bpa_num, params.ipb_num, params.bpa_num * params.ipb_num,
            describe_limit(experiments)
        );
    }
}

/// `0` means "no limit" in `compare_schedulers_iterations_with_limit`.
fn describe_limit(experiments: usize) -> String {
    if experiments == 0 { "all".to_string() } else { experiments.to_string() }
}

fn execute_quick(params: &parameters::Parameters, seed: u64, verbose: bool, experiments: usize) {
    let comparison =
        benchmark::compare_schedulers_iterations_with_limit(params, seed, verbose, 1, experiments);
    let table = benchmark::format_table(&comparison);
    println!("{}", table);
}

pub fn run_standard(
    params: &parameters::Parameters,
    seed: u64,
    verbose: bool,
    iterations: usize,
    experiments: usize,
) {
    crate::cli::classes::require(params);
    if verbose {
        println!("Running scheduler benchmark...\n");
    }
    let comparison = benchmark::compare_schedulers_iterations_with_limit(
        params, seed, verbose, iterations, experiments,
    );
    let table = benchmark::format_table(&comparison);
    println!("{}", table);

    let distribution = benchmark::format_efficiency_distribution(&comparison);
    println!("{}", distribution);

    let scenarios = vec![("default".to_string(), comparison)];
    if let Err(e) = save_report("schedulers", scenarios) {
        eprintln!("Warning: Failed to save report: {}", e);
    }
}

/// 2D failure analysis: the 3x3 `fail_rate` x `downtime` grid behind
/// `--bench resilience`. Mirrors `run_priority`.
pub fn run_2d(params: &parameters::Parameters, seed: u64, verbose: bool, iterations: usize) {
    crate::cli::classes::require(params);
    let scenarios = benchmark::run_2d_analysis_iterations(params, seed, verbose, iterations);
    let summary = benchmark::format_2d_summary(&scenarios);
    println!("{}", summary);
    if let Err(e) = save_report("2d", scenarios) {
        eprintln!("Warning: Failed to save report: {}", e);
    }
}

pub fn run_priority(params: &parameters::Parameters, seed: u64, verbose: bool, iterations: usize) {
    crate::cli::classes::require(params);
    let scenarios = benchmark::run_priority_analysis_iterations(params, seed, verbose, iterations);
    let summary = benchmark::format_priority_summary(&scenarios);
    println!("{}", summary);
    if let Err(e) = save_report("priority", scenarios) {
        eprintln!("Warning: Failed to save report: {}", e);
    }
}

pub fn run_transit(params: &parameters::Parameters, seed: u64, verbose: bool, iterations: usize) {
    crate::cli::classes::require(params);
    let scenarios = benchmark::run_transit_analysis_iterations(params, seed, verbose, iterations);
    let summary = benchmark::format_transit_summary(&scenarios);
    println!("{}", summary);
    if let Err(e) = save_report("transit", scenarios) {
        eprintln!("Warning: Failed to save report: {}", e);
    }
}

pub fn run_backlog(params: &parameters::Parameters, seed: u64, verbose: bool, iterations: usize) {
    crate::cli::classes::require(params);
    let scenarios = benchmark::run_backlog_analysis_iterations(params, seed, verbose, iterations);
    let summary = benchmark::format_backlog_summary(&scenarios);
    println!("{}", summary);
    if let Err(e) = save_report("backlog", scenarios) {
        eprintln!("Warning: Failed to save report: {}", e);
    }
}

/// Where a benchmark's report goes: the checkout's `docs/benchmarks`, else the current directory,
/// as for `-t` and `--plot`, so a CLI installed outside any checkout makes no `docs/` (#8).
pub fn report_dir(checkout: Option<PathBuf>) -> PathBuf {
    checkout.map_or_else(|| PathBuf::from("."), |root| root.join("docs").join("benchmarks"))
}

fn save_report(type_name: &str, scenarios: Vec<(String, benchmark::SchedulerComparison)>) -> std::io::Result<()> {
    simlab::report::save(&report_dir(simlab::fidelity::checkout::root()), type_name, scenarios)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Before #8 every report went to `docs/benchmarks` under the current directory, which made a
    /// `docs/` wherever an installed CLI was run.
    #[test]
    fn a_report_goes_to_the_checkout_else_here() {
        assert_eq!(report_dir(Some("/repo".into())), PathBuf::from("/repo/docs/benchmarks"));
        assert_eq!(report_dir(None), PathBuf::from("."));
    }
}
