//! CLI command routing. Split out of `main.rs` (C7): that file was 422 LOC
//! against the 250 limit. Pure move — the dispatch chain, the benchmark and
//! comparison routers and their error exits are unchanged, only relocated.
//!
//! The two arms that address the FLEET rather than running a simulation here —
//! `--deploy <verb>` and `--detach` — moved to `fleet.rs` at S-101b, when this file
//! reached 248 of the same 250 limit. They still come first in [`dispatch_command`],
//! and for the reason documented there: both always address the fleet, so the clock
//! and failure flags are live whatever `--fidelity` says.

use super::*;
use crate::cli::inert::{warn_inert_clocks, warn_inert_failure_rate};
use crate::simulate::{build_scenario, run_comparison, run_simulation};
use simlab::fidelity::{self, Fidelity};

pub(crate) fn dispatch_command(params: &parameters::Parameters, cli: &Cli) {
    if cli.detach { crate::fleet::dispatch_detach(params, cli); return; }
    if let Some(verb) = cli.deploy { crate::fleet::dispatch_deploy(params, cli, verb); return; }
    warn_inert_clocks(cli);
    warn_inert_failure_rate(cli, params.fail_rate);
    if cli.fidelity != Fidelity::Local { dispatch_fidelity(params, cli); return; }
    if should_run_benchmark(cli) { dispatch_benchmark(params, cli); return; }
    if !cli.compare.is_empty() { dispatch_comparison(params, cli); return; }
    dispatch_other(params, cli);
}

fn dispatch_fidelity(params: &parameters::Parameters, cli: &Cli) {
    crate::params::refuse_unorderable_week(params, cli);
    let (_, events) = build_scenario(params, cli);
    let spec = fidelity::spec(params, cli.seed, cli.time_factor(), cli.time_budget_secs());
    match spec.and_then(|spec| fidelity::run(params, &events, cli.fidelity, &spec)) {
        Ok(run) => report_fidelity_run(&run, cli),
        Err(e) => { eprintln!("Error: {e}"); std::process::exit(1); }
    }
}

/// The bridge runs ONE simulation, so a sweep over it would silently be a sweep
/// in one process. Refused by name rather than half-honored.
///
/// Called from `main` BEFORE `handle_special_modes`, not from [`dispatch_fidelity`]
/// where it used to live (S-105a): `--interactive` returns from that function and never
/// reaches dispatch at all, so it would otherwise escape the refusal.
pub(crate) fn reject_multi_run_modes(cli: &Cli) {
    if cli.fidelity == Fidelity::Local || !is_multi_run_mode(cli) {
        return;
    }
    eprintln!("Error: --fidelity {} runs one simulation; it cannot be combined with \
               --bench/--compare/--sweep/--curves/--montecarlo/--sensitivity/\
               --interactive/--size-lab/--load",
              cli.fidelity.name());
    std::process::exit(1);
}

/// `--lab` replaces the facility in `simulate::build_scenario`, which a single run and
/// `--compare schedulers` both go through. Every other mode builds `Graph::build(params)`
/// for itself — a sweep or a benchmark VARIES the facility — so it would run
/// the statistical lab under the declared one's name. Refused by name instead, like
/// [`reject_multi_run_modes`]. Called from `main` before any mode runs, for the same reason.
pub(crate) fn reject_unsupported_lab(cli: &Cli) {
    if let Some(why) = cli.lab.as_ref().and_then(|_| lab_conflict(cli)) {
        eprintln!("Error: --lab {why}");
        std::process::exit(1);
    }
}

/// The refusal for a `--lab` run, if it is one. A declared lab has no fleet yet: a
/// device's identity is bench-major on a fixed `ipb_num` (`transport::identity`), which
/// benches of unequal size do not have.
pub(crate) fn lab_conflict(cli: &Cli) -> Option<&'static str> {
    if cli.fidelity != Fidelity::Local || cli.deploy.is_some() || cli.detach {
        return Some("runs locally for now; it cannot be combined with --fidelity cloud, --deploy or --detach");
    }
    let compares_configs = cli.compare.first().is_some_and(|mode| mode != "schedulers");
    let rebuilds = [
        cli.bench.is_some(), cli.sweep.is_some(), cli.curves.is_some(), cli.montecarlo.is_some(),
        cli.sensitivity.is_some(), cli.interactive, compares_configs,
    ];
    rebuilds.contains(&true).then_some(
        "supports a single run and --compare schedulers; --bench/--sweep/--curves/--montecarlo/\
         --sensitivity/--interactive/--compare configs build their own facility",
    )
}

/// A slice rather than a nine-term `||` chain: same answer, one branch instead of
/// ten, and testable without exiting the process.
pub(crate) fn is_multi_run_mode(cli: &Cli) -> bool {
    [
        cli.bench.is_some(), !cli.compare.is_empty(), cli.sweep.is_some(),
        cli.curves.is_some(), cli.montecarlo.is_some(), cli.sensitivity.is_some(),
        cli.interactive, cli.sizing.size_lab, cli.sizing.load,
    ]
    .contains(&true)
}

/// The notes print BEFORE the metrics: every ratio below them describes the run that actually
/// happened, on the mechanism that actually ran it.
///
/// Formatting them is `fidelity::Run`'s since S-171 — the server journals the same six lines,
/// so a Logs view shows what a terminal would — and printing them stays HERE, with `println!`,
/// so this binary's stdout is byte-identical to what it has always been. The two used to be
/// `report_caveats` and `report_mechanism`; they are `Run::caveats` and `Run::mechanism` now,
/// verbatim, and their order is the order this loop prints.
fn report_fidelity_run(run: &fidelity::Run, cli: &Cli) {
    for note in run.notes(cli.time_budget_secs()) {
        println!("{note}");
    }
    print_results(&run.results);
}

fn dispatch_other(params: &parameters::Parameters, cli: &Cli) {
    if cli::sizing::run(params, cli) { return; }
    if is_single_rule_analysis(cli) {
        crate::params::declare_analysis_inputs(params, cli);
    }
    if handle_analysis_commands(params, cli) { return; }
    if handle_sweep_commands(params, cli) { return; }
    if cli::seeds::run(params, cli) { return; }
    run_simulation(params, cli);
}

fn is_single_rule_analysis(cli: &Cli) -> bool {
    [cli.sweep.is_some(), cli.curves.is_some(), cli.montecarlo.is_some(), cli.sensitivity.is_some()].contains(&true)
}

fn handle_analysis_commands(params: &parameters::Parameters, cli: &Cli) -> bool {
    if cli.curves.is_some() { cli::curves::run(params, cli); return true; }
    if cli.montecarlo.is_some() { cli::montecarlo::run(params, cli); return true; }
    if cli.sensitivity.is_some() { sensitivity::run(params, cli); return true; }
    false
}

fn handle_sweep_commands(params: &parameters::Parameters, cli: &Cli) -> bool {
    if let Some(sweep_spec) = &cli.sweep {
        dispatch_sweep(params, cli, sweep_spec);
        return true;
    }
    false
}

fn dispatch_sweep(params: &parameters::Parameters, cli: &Cli, spec: &str) {
    if let Some((param, value)) = spec.split_once('=') {
        if param == "dist_balance" {
            if let Ok(steps) = value.parse::<u32>() {
                run_sweep(params, cli, steps);
            } else {
                eprintln!("Error: dist_balance sweep requires integer steps (e.g., dist_balance=10)");
                std::process::exit(1);
            }
        } else {
            dispatch_param_sweep(params, cli, param, value);
        }
    } else {
        eprintln!("Error: sweep format must be param=value (e.g., b2b_time=2,5,10 or fail_rate=0.01:0.10:0.02)");
        std::process::exit(1);
    }
}

fn dispatch_param_sweep(params: &parameters::Parameters, cli: &Cli, param: &str, values: &str) {
    paramsweep::run_single(params, cli, param, values);
}

pub(crate) fn should_run_benchmark(cli: &Cli) -> bool {
    cli.bench.is_some()
}

fn dispatch_comparison(params: &parameters::Parameters, cli: &Cli) {
    validate_comparison_args(cli);
    let mode = &cli.compare[0];
    match mode.as_str() {
        "schedulers" => run_comparison(params, cli),
        "configs" => compare::run(cli),
        _ => comparison_error(mode),
    }
}

pub(crate) fn validate_comparison_args(cli: &Cli) {
    if cli.compare.is_empty() {
        comparison_usage_error();
    }
    let expected = expected_args_for_mode(&cli.compare[0]);
    if expected > 0 && cli.compare.len() != expected {
        comparison_count_error(&cli.compare[0], expected - 1);
    }
}

pub(crate) fn expected_args_for_mode(mode: &str) -> usize {
    match mode {
        "schedulers" => 2,
        "configs" => 3,
        _ => 0
    }
}

fn comparison_usage_error() {
    eprintln!("Error: --compare requires arguments. Usage: --compare schedulers <list> or --compare configs <file1> <file2>");
    std::process::exit(1);
}

fn comparison_count_error(mode: &str, expected: usize) {
    eprintln!("Error: --compare {} requires {} arguments", mode, expected);
    std::process::exit(1);
}

fn comparison_error(mode: &str) {
    eprintln!("Error: Invalid comparison mode '{}'. Valid modes: schedulers, configs", mode);
    std::process::exit(1);
}

fn dispatch_benchmark(params: &parameters::Parameters, cli: &Cli) {
    let bench_type = cli.bench.as_ref().unwrap().as_str();
    run_benchmark_by_type(params, cli, bench_type);
}

pub(crate) fn run_benchmark_by_type(params: &parameters::Parameters, cli: &Cli, bench_type: &str) {
    match bench_type {
        "quick" => run_quick_bench(params, cli),
        "resilience" => benchmark::run_2d(params, cli.seed, cli.verbose, cli.bench_iterations),
        "standard" => run_standard_bench(params, cli),
        "priority" => benchmark::run_priority(params, cli.seed, cli.verbose, cli.bench_iterations),
        "transit" => benchmark::run_transit(params, cli.seed, cli.verbose, cli.bench_iterations),
        "backlog" => benchmark::run_backlog(params, cli.seed, cli.verbose, cli.bench_iterations),
        _ => benchmark_type_error(bench_type)
    }
}

fn run_quick_bench(params: &parameters::Parameters, cli: &Cli) {
    benchmark::run_quick(
        params, cli.seed, cli.verbose, cli.bench_experiments, cli.facility_size.is_some(),
    );
}

fn run_standard_bench(params: &parameters::Parameters, cli: &Cli) {
    benchmark::run_standard(
        params, cli.seed, cli.verbose, cli.bench_iterations, cli.bench_experiments,
    );
}

fn benchmark_type_error(bench_type: &str) {
    eprintln!("Error: Invalid benchmark type '{}'. Valid types: quick, standard, resilience, priority, transit, backlog", bench_type);
    std::process::exit(1);
}

#[cfg(test)]
#[path = "dispatchtests.rs"]
mod tests;
